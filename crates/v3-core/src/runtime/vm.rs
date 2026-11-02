use crate::config::RuntimeConfig;
use crate::contracts::votes::{VoteSink, VoteVector, VOTE_SINK_COUNT};
use crate::contracts::OUTPUT_SLOT_COUNT;
use crate::contracts::{
    InputReference, SignalWrites, MAX_GATE_SLOTS, SHARED_MEMORY_SLOTS, SIGNAL_CHANNEL_COUNT,
};
use crate::genome::analysis::vm_jump_target;
use crate::genome::{VmBackendDef, VmInstruction};
use crate::ledger::{applied_debit, observe_energy_change, DeathCause};
use crate::runtime::inputs::{resolve_input, ResolveCtx};
use crate::runtime::routing::RouteGateMap;
use crate::runtime::types::{
    sanitize_f32, shared_memory_write_changed, MeshSideOutputs, NodeResult,
};
use crate::sensors::perception::SensorSnapshot;

/// Execute a VM backend node.
///
/// # Arguments
/// - `def`: the VM backend genome definition
/// - `input_refs`: the node's InputReference list (from NodeGenome.input_refs)
/// - `upstream_slots`: incoming output slots from the previous node (or zeroed for entry)
/// - `energy`: creature's current energy; the dispatch's opcode and activity-ramp
///   charges are accumulated locally and subtracted once on the way out; NOT
///   restored on exhaustion
/// - `energy_consumed`: total energy consumed this tick so far (for dynamic introspection)
/// - `shared_memory`: creature's persistent shared memory (16 f32 slots); NOT modified on energy exhaustion
/// - `prev_shared_memory`: snapshot of shared memory from previous tick (read-only)
/// - `sensors`: pre-assembled sensor snapshot (local + extended perception)
/// - `config`: runtime config (max_vm_steps, vm.opcode_cost_multiplier,
///   vm.step_ramp_allowance, vm.step_ramp_cost)
/// - `side_outputs`: mesh-scoped side outputs (action queue, priority bid) that persist across hops
///
/// # Returns
/// `NodeResult` — the mesh executor checks `energy_exhausted` and routes on the gates.
#[allow(clippy::too_many_arguments)]
pub(crate) fn execute_vm_node(
    def: &VmBackendDef,
    input_refs: &[InputReference],
    upstream_slots: &[f32; OUTPUT_SLOT_COUNT],
    energy: &mut f32,
    energy_consumed: f32,
    shared_memory: &mut [f32; SHARED_MEMORY_SLOTS],
    prev_shared_memory: &[f32; SHARED_MEMORY_SLOTS],
    sensors: &SensorSnapshot,
    config: &RuntimeConfig,
    side_outputs: &mut MeshSideOutputs,
) -> NodeResult {
    execute_vm_node_impl(
        def,
        input_refs,
        upstream_slots,
        energy,
        energy_consumed,
        shared_memory,
        prev_shared_memory,
        sensors,
        config,
        side_outputs,
        NoopVmTraceSink,
    )
    .0
}

/// Compile-time hook for observing VM execution without duplicating the opcode loop.
///
/// The normal executor uses [`NoopVmTraceSink`], whose calls optimize away. The
/// traced executor supplies the recording implementation from `traced_vm`.
pub(crate) trait VmTraceSink {
    type Output;

    fn finish_empty(
        self,
        def: &VmBackendDef,
        upstream_slots: &[f32; OUTPUT_SLOT_COUNT],
    ) -> Self::Output;

    #[inline]
    fn before_instruction(&mut self, _pc: usize, _instruction: &VmInstruction, _registers: &[f32]) {
    }

    #[inline]
    fn record_slot_write(&mut self, _slot_idx: usize, _old_value: f32, _new_value: f32) {}

    #[inline]
    fn after_instruction(
        &mut self,
        _pc: usize,
        _instruction: &VmInstruction,
        _energy_cost: f32,
        _energy_after: f32,
        _registers: &[f32],
    ) {
    }

    fn finish(
        self,
        def: &VmBackendDef,
        registers: &[f32],
        payload: [f32; OUTPUT_SLOT_COUNT],
    ) -> Self::Output;
}

pub(crate) struct NoopVmTraceSink;

impl VmTraceSink for NoopVmTraceSink {
    type Output = ();

    #[inline]
    fn finish_empty(self, _def: &VmBackendDef, _upstream_slots: &[f32; OUTPUT_SLOT_COUNT]) {}

    #[inline]
    fn finish(self, _def: &VmBackendDef, _registers: &[f32], _payload: [f32; OUTPUT_SLOT_COUNT]) {}
}

#[allow(clippy::too_many_arguments)]
#[allow(
    clippy::too_many_lines,
    reason = "the opcode dispatch match covers every VM instruction; keeping \
              them in one interpreter loop keeps the stack and trace sink local"
)]
pub(crate) fn execute_vm_node_impl<T: VmTraceSink>(
    def: &VmBackendDef,
    input_refs: &[InputReference],
    upstream_slots: &[f32; OUTPUT_SLOT_COUNT],
    energy: &mut f32,
    energy_consumed: f32,
    shared_memory: &mut [f32; SHARED_MEMORY_SLOTS],
    prev_shared_memory: &[f32; SHARED_MEMORY_SLOTS],
    sensors: &SensorSnapshot,
    config: &RuntimeConfig,
    side_outputs: &mut MeshSideOutputs,
    mut trace_sink: T,
) -> (NodeResult, T::Output) {
    // Safety: register_count == 0 → immediate halt.
    let reg_count = def.register_count as usize;
    if reg_count == 0 {
        let result = NodeResult::halted(*upstream_slots, RouteGateMap::default());
        return (result, trace_sink.finish_empty(def, upstream_slots));
    }

    // Safety: empty program → immediate halt.
    let program_len = def.program.len();
    if program_len == 0 {
        let result = NodeResult::halted(*upstream_slots, RouteGateMap::default());
        return (result, trace_sink.finish_empty(def, upstream_slots));
    }

    let max_steps = config.max_vm_steps.max(1) as usize;
    let cost_mult = config.vm.opcode_cost_multiplier;
    let ramp_allowance = config.vm.step_ramp_allowance;
    let ramp_cost = config.vm.step_ramp_cost;

    // Stack-allocated registers covering the full u8 range (256 * 4 = 1KB).
    const MAX_REGS: usize = 256;
    let mut regs = [0.0f32; MAX_REGS];
    let mut payload: [f32; OUTPUT_SLOT_COUNT] = *upstream_slots;
    // This dispatch's vote contribution (T19.F03): starts at zeros, sums the
    // dispatch's own `AddVote`s, and is staged wherever the dispatch commits.
    let mut vote_contribution: VoteVector = [0.0; VOTE_SINK_COUNT];
    let mut route_gates = RouteGateMap::default();
    let mut pc: usize = 0;
    let mut steps: usize = 0;

    // Working copy of shared memory slots (64 bytes — unconditional copy).
    let mut slot_copy: [f32; SHARED_MEMORY_SLOTS] = *shared_memory;
    // Working copy of the tick's signal writes (T27.F02), committed with the
    // memory copy.
    let mut signal_copy: SignalWrites = side_outputs.surfaces.signals;

    // What this dispatch owes so far (T03.F10). Held in `f64` and settled once
    // on the way out: summed into `f32` energy step by step, every charge below
    // the energy's ulp — which is every ordinary step at production defaults —
    // would round away.
    let mut debt: f64 = 0.0;

    /// Commit the working slot copy back to the creature's shared memory and
    /// the signal copy to the tick's signal writes (T27.F02), and stage this
    /// dispatch's vote contribution (T19.F03). Every exit of the
    /// opcode loop but energy exhaustion passes through here, which is exactly
    /// the boundary at which a dispatch commits. The two pre-loop returns
    /// (no registers, empty program) execute nothing and stage nothing.
    macro_rules! commit_slots {
        () => {
            *shared_memory = slot_copy;
            side_outputs.surfaces.signals = signal_copy;
            side_outputs.stage_vote_contribution(&vote_contribution);
        };
    }

    /// Energy the creature still has once this dispatch's debt is settled.
    macro_rules! effective_energy {
        () => {
            f64::from(*energy) - debt
        };
    }

    let result = loop {
        if steps >= max_steps {
            commit_slots!();
            break NodeResult::halted(payload, route_gates);
        }

        // Soft default: if control flow lands outside the program, halt cleanly.
        if pc >= program_len {
            commit_slots!();
            break NodeResult::halted(payload, route_gates);
        }

        let instr = &def.program[pc];
        // `steps` counts instructions already executed, so this is the k-th.
        let charge = step_charge(
            opcode_base_cost(instr),
            cost_mult,
            steps + 1,
            ramp_allowance,
            ramp_cost,
        );
        let step_energy_cost = charge as f32;

        trace_sink.before_instruction(pc, instr, &regs[..reg_count]);

        // Charge before executing; exhaustion halts without side effects.
        let effective_before = effective_energy!();
        debt += charge;
        let effective = effective_energy!();
        observe_energy_change(
            &mut side_outputs.energy_observation.pending_cause,
            effective_before,
            effective,
            DeathCause::VmCompute,
        );
        if effective <= 0.0 {
            // Do NOT commit memory.
            trace_sink.after_instruction(
                pc,
                instr,
                step_energy_cost,
                effective as f32,
                &regs[..reg_count],
            );
            break NodeResult::exhausted();
        }

        steps += 1;
        side_outputs.work_counters.vm_steps += 1;
        let mut next_pc = pc + 1;

        match instr {
            VmInstruction::Noop => {}

            VmInstruction::LoadConst { dst, const_idx } => {
                let val = if def.constants.is_empty() {
                    0.0
                } else {
                    def.constants[(*const_idx as usize).rem_euclid(def.constants.len())]
                };
                regs[nr(*dst, reg_count)] = sanitize_f32(val);
            }

            VmInstruction::Move { dst, src } => {
                let val = regs[nr(*src, reg_count)];
                regs[nr(*dst, reg_count)] = sanitize_f32(val);
            }

            VmInstruction::Add { dst, a, b } => {
                regs[nr(*dst, reg_count)] =
                    sanitize_f32(regs[nr(*a, reg_count)] + regs[nr(*b, reg_count)]);
            }

            VmInstruction::Sub { dst, a, b } => {
                regs[nr(*dst, reg_count)] =
                    sanitize_f32(regs[nr(*a, reg_count)] - regs[nr(*b, reg_count)]);
            }

            VmInstruction::Mul { dst, a, b } => {
                regs[nr(*dst, reg_count)] =
                    sanitize_f32(regs[nr(*a, reg_count)] * regs[nr(*b, reg_count)]);
            }

            VmInstruction::Div { dst, a, b } => {
                let divisor = regs[nr(*b, reg_count)];
                let val = if divisor == 0.0 {
                    0.0
                } else {
                    regs[nr(*a, reg_count)] / divisor
                };
                regs[nr(*dst, reg_count)] = sanitize_f32(val);
            }

            VmInstruction::Min { dst, a, b } => {
                regs[nr(*dst, reg_count)] =
                    sanitize_f32(regs[nr(*a, reg_count)].min(regs[nr(*b, reg_count)]));
            }

            VmInstruction::Max { dst, a, b } => {
                regs[nr(*dst, reg_count)] =
                    sanitize_f32(regs[nr(*a, reg_count)].max(regs[nr(*b, reg_count)]));
            }

            VmInstruction::Abs { dst, src } => {
                regs[nr(*dst, reg_count)] = sanitize_f32(regs[nr(*src, reg_count)].abs());
            }

            VmInstruction::Neg { dst, src } => {
                regs[nr(*dst, reg_count)] = sanitize_f32(-regs[nr(*src, reg_count)]);
            }

            VmInstruction::Clamp01 { dst, src } => {
                regs[nr(*dst, reg_count)] = sanitize_f32(regs[nr(*src, reg_count)].clamp(0.0, 1.0));
            }

            VmInstruction::CmpGt { dst, a, b } => {
                regs[nr(*dst, reg_count)] = if regs[nr(*a, reg_count)] > regs[nr(*b, reg_count)] {
                    1.0
                } else {
                    0.0
                };
            }

            VmInstruction::CmpLt { dst, a, b } => {
                regs[nr(*dst, reg_count)] = if regs[nr(*a, reg_count)] < regs[nr(*b, reg_count)] {
                    1.0
                } else {
                    0.0
                };
            }

            VmInstruction::CmpEq { dst, a, b, eps } => {
                // eps register value clamped to [1e-6, 1.0]
                let eps_val = regs[nr(*eps, reg_count)].clamp(1e-6, 1.0);
                let diff = (regs[nr(*a, reg_count)] - regs[nr(*b, reg_count)]).abs();
                regs[nr(*dst, reg_count)] = if diff <= eps_val { 1.0 } else { 0.0 };
            }

            VmInstruction::And { dst, a, b } => {
                let ta = is_truthy(regs[nr(*a, reg_count)]);
                let tb = is_truthy(regs[nr(*b, reg_count)]);
                regs[nr(*dst, reg_count)] = if ta && tb { 1.0 } else { 0.0 };
            }

            VmInstruction::Or { dst, a, b } => {
                let ta = is_truthy(regs[nr(*a, reg_count)]);
                let tb = is_truthy(regs[nr(*b, reg_count)]);
                regs[nr(*dst, reg_count)] = if ta || tb { 1.0 } else { 0.0 };
            }

            VmInstruction::Not { dst, src } => {
                regs[nr(*dst, reg_count)] = if is_truthy(regs[nr(*src, reg_count)]) {
                    0.0
                } else {
                    1.0
                };
            }

            VmInstruction::ToI32 { dst, src } => {
                // Round ties-away-from-zero, store as f32.
                let val = regs[nr(*src, reg_count)].round();
                regs[nr(*dst, reg_count)] = sanitize_f32(val);
            }

            VmInstruction::ToU8 { dst, src } => {
                // Clamp [0, 255], round, store as f32.
                let clamped = regs[nr(*src, reg_count)].clamp(0.0, 255.0);
                regs[nr(*dst, reg_count)] = sanitize_f32(clamped.round());
            }

            VmInstruction::ToBool { dst, src } => {
                regs[nr(*dst, reg_count)] = if is_truthy(regs[nr(*src, reg_count)]) {
                    1.0
                } else {
                    0.0
                };
            }

            VmInstruction::JumpIfZero { cond, offset } => {
                if !is_truthy(regs[nr(*cond, reg_count)]) {
                    next_pc = vm_jump_target(pc, *offset, program_len);
                }
            }

            VmInstruction::Jump { offset } => {
                next_pc = vm_jump_target(pc, *offset, program_len);
            }

            VmInstruction::ReadInput {
                dst,
                ref_idx,
                sub_idx,
            } => {
                let val = if (*ref_idx as usize) < input_refs.len() {
                    // A brain introspecting mid-dispatch sees what it has left
                    // after the charges it already owes, and counts them as
                    // consumed this tick.
                    let ctx = ResolveCtx {
                        sensors,
                        upstream_slots,
                        energy: effective as f32,
                        energy_consumed: energy_consumed + debt as f32,
                        action_queue: &side_outputs.action_queue,
                        votes: &side_outputs.votes,
                        previous_pass_votes: &side_outputs.previous_pass_votes,
                        commit_counts: &side_outputs.commit_counts,
                        mesh_hops: side_outputs.work_counters.mesh_hops,
                    };
                    resolve_input(&input_refs[*ref_idx as usize], *sub_idx, &ctx)
                } else {
                    0.0 // soft default: out-of-range ref_idx
                };
                regs[nr(*dst, reg_count)] = sanitize_f32(val);
            }

            VmInstruction::WriteInternalPayload { slot_idx, src } => {
                if (*slot_idx as usize) < OUTPUT_SLOT_COUNT {
                    payload[*slot_idx as usize] = regs[nr(*src, reg_count)];
                }
                // invalid slot: write ignored
            }

            VmInstruction::WriteActionParam { field_idx, src } => {
                // The parameter surface (T11.F27): `field_idx` is the
                // `ActionParamField::ALL` position, overwriting. An invalid
                // field is ignored.
                if let Some(param) = side_outputs
                    .surfaces
                    .action_params
                    .get_mut(usize::from(*field_idx))
                {
                    *param = regs[nr(*src, reg_count)];
                }
            }

            VmInstruction::AddVote { sink, src } => {
                // The contribution is accumulated and committed at the
                // dispatch boundary; the pass end reads the summed votes
                // (T19.F04). An invalid sink writes nothing and still costs.
                if let Some(vote_sink) = VoteSink::from_index(*sink as usize) {
                    vote_contribution[vote_sink.index()] += regs[nr(*src, reg_count)];
                }
            }

            VmInstruction::ReadActionQueueLength { dst } => {
                regs[nr(*dst, reg_count)] = side_outputs.action_queue.len() as f32;
            }

            VmInstruction::ReadActionQueueType { index_src, dst } => {
                let idx = regs[nr(*index_src, reg_count)] as usize;
                regs[nr(*dst, reg_count)] = side_outputs.action_queue.action_type_at(idx);
            }

            VmInstruction::ReadActionQueueParam {
                index_src,
                param_slot,
                dst,
            } => {
                let idx = regs[nr(*index_src, reg_count)] as usize;
                regs[nr(*dst, reg_count)] = side_outputs
                    .action_queue
                    .param_at(idx, *param_slot as usize);
            }

            VmInstruction::SetPriorityBid { src } => {
                // Record only (T19.F02): the mesh settles the bid once at the
                // end of the evaluation. Last write wins; a negative or
                // non-finite read is no bid.
                let raw = regs[nr(*src, reg_count)];
                side_outputs.priority_bid = if raw.is_finite() && raw > 0.0 {
                    raw
                } else {
                    0.0
                };
            }

            VmInstruction::WriteRouteGate { slot, src } => {
                let s = *slot as usize;
                if s < MAX_GATE_SLOTS {
                    route_gates.scores[s] = sanitize_f32(regs[nr(*src, reg_count)]);
                }
            }

            VmInstruction::Halt => {
                commit_slots!();
                trace_sink.after_instruction(
                    pc,
                    instr,
                    step_energy_cost,
                    effective_energy!() as f32,
                    &regs[..reg_count],
                );
                break NodeResult::halted(payload, route_gates);
            }

            VmInstruction::LoadSlot { dst, slot_reg } => {
                let idx = (regs[nr(*slot_reg, reg_count)] as i64).rem_euclid(16) as usize;
                regs[nr(*dst, reg_count)] = sanitize_f32(slot_copy[idx]);
            }

            VmInstruction::StoreSlot { slot_reg, src } => {
                let idx = (regs[nr(*slot_reg, reg_count)] as i64).rem_euclid(16) as usize;
                let old_value = slot_copy[idx];
                let new_value = sanitize_f32(regs[nr(*src, reg_count)]);
                slot_copy[idx] = new_value;
                side_outputs.work_counters.shared_memory_writes_changed +=
                    u32::from(shared_memory_write_changed(old_value, new_value));
                trace_sink.record_slot_write(idx, old_value, new_value);
            }

            VmInstruction::LoadSlotImm { dst, slot_idx } => {
                let idx = (*slot_idx as usize) % 16;
                regs[nr(*dst, reg_count)] = sanitize_f32(slot_copy[idx]);
            }

            VmInstruction::WriteSignal { channel, src } => {
                signal_copy[usize::from(*channel) % SIGNAL_CHANNEL_COUNT] =
                    Some(sanitize_f32(regs[nr(*src, reg_count)]));
            }

            VmInstruction::StoreSlotImm { slot_idx, src } => {
                let idx = (*slot_idx as usize) % 16;
                let old_value = slot_copy[idx];
                let new_value = sanitize_f32(regs[nr(*src, reg_count)]);
                slot_copy[idx] = new_value;
                side_outputs.work_counters.shared_memory_writes_changed +=
                    u32::from(shared_memory_write_changed(old_value, new_value));
                trace_sink.record_slot_write(idx, old_value, new_value);
            }

            VmInstruction::LoadSlotPrev { dst, slot_idx } => {
                let idx = (*slot_idx as usize) % 16;
                regs[nr(*dst, reg_count)] = sanitize_f32(prev_shared_memory[idx]);
            }

            VmInstruction::ClearSlot { slot_idx } => {
                let idx = (*slot_idx as usize) % 16;
                let old_value = slot_copy[idx];
                slot_copy[idx] = 0.0;
                side_outputs.work_counters.shared_memory_writes_changed +=
                    u32::from(shared_memory_write_changed(old_value, 0.0));
                trace_sink.record_slot_write(idx, old_value, 0.0);
            }
        }

        trace_sink.after_instruction(
            pc,
            instr,
            step_energy_cost,
            effective_energy!() as f32,
            &regs[..reg_count],
        );

        pc = next_pc;
    };

    // Single settlement: every exit path leaves the loop here, so the dispatch's
    // accumulated charge rounds against the creature's energy exactly once.
    let before = *energy;
    let effective_before_settlement = effective_energy!();
    *energy -= debt as f32;
    side_outputs.energy_observation.vm_compute += applied_debit(before, *energy);
    // A positive effective remainder can round to stored zero. Observe that
    // final compute crossing without changing the node result or queued actions.
    observe_energy_change(
        &mut side_outputs.energy_observation.pending_cause,
        effective_before_settlement,
        f64::from(*energy),
        DeathCause::VmCompute,
    );
    let trace = trace_sink.finish(def, &regs[..reg_count], payload);
    (result, trace)
}

/// Energy charged for the `k`-th instruction executed within one node dispatch
/// (`k` from 1): the unchanged base opcode term plus the activity ramp, which
/// rises linearly with the step index once `allowance` steps have run.
///
/// Returned in `f64` because the caller sums these into one settlement; the
/// individual charges are routinely below the ulp of an `f32` energy.
#[inline]
pub(crate) fn step_charge(
    base_cost: f32,
    cost_mult: f32,
    k: usize,
    allowance: u32,
    ramp_cost: f32,
) -> f64 {
    let excess = k.saturating_sub(allowance as usize);
    f64::from(base_cost) * f64::from(cost_mult) + f64::from(ramp_cost) * excess as f64
}

/// Normalize a register index via rem_euclid wrapping.
#[inline]
pub(crate) fn nr(idx: u8, reg_count: usize) -> usize {
    (idx as usize).rem_euclid(reg_count)
}

/// Boolean truthiness: value >= 0.5.
#[inline]
pub(crate) fn is_truthy(v: f32) -> bool {
    v >= 0.5
}

/// Base energy cost per opcode per v3-vm-isa-spec.md Section 6.
pub(crate) fn opcode_base_cost(instr: &crate::genome::VmInstruction) -> f32 {
    use crate::genome::VmInstruction;
    match instr {
        VmInstruction::Noop => 0.05,
        VmInstruction::LoadConst { .. } => 0.08,
        VmInstruction::Move { .. } => 0.08,
        VmInstruction::Add { .. } => 0.12,
        VmInstruction::Sub { .. } => 0.12,
        VmInstruction::Mul { .. } => 0.12,
        VmInstruction::Div { .. } => 0.16,
        VmInstruction::Min { .. } => 0.12,
        VmInstruction::Max { .. } => 0.12,
        VmInstruction::Abs { .. } => 0.10,
        VmInstruction::Neg { .. } => 0.10,
        VmInstruction::Clamp01 { .. } => 0.10,
        VmInstruction::CmpGt { .. } => 0.12,
        VmInstruction::CmpLt { .. } => 0.12,
        VmInstruction::CmpEq { .. } => 0.12,
        VmInstruction::And { .. } => 0.12,
        VmInstruction::Or { .. } => 0.12,
        VmInstruction::Not { .. } => 0.10,
        VmInstruction::ToI32 { .. } => 0.10,
        VmInstruction::ToU8 { .. } => 0.10,
        VmInstruction::ToBool { .. } => 0.10,
        VmInstruction::JumpIfZero { .. } => 0.14,
        VmInstruction::Jump { .. } => 0.10,
        VmInstruction::ReadInput { .. } => 0.12,
        VmInstruction::WriteInternalPayload { .. } => 0.14,
        VmInstruction::WriteActionParam { .. } => 0.14,
        VmInstruction::AddVote { .. } => 0.14,
        VmInstruction::ReadActionQueueLength { .. } => 0.08,
        VmInstruction::ReadActionQueueType { .. } => 0.12,
        VmInstruction::ReadActionQueueParam { .. } => 0.12,
        VmInstruction::SetPriorityBid { .. } => 0.20,
        VmInstruction::WriteRouteGate { .. } => 0.10,
        VmInstruction::Halt => 0.05,
        VmInstruction::LoadSlot { .. } => 0.12,
        VmInstruction::StoreSlot { .. } => 0.14,
        VmInstruction::LoadSlotImm { .. } => 0.10,
        VmInstruction::StoreSlotImm { .. } => 0.12,
        VmInstruction::WriteSignal { .. } => 0.12,
        VmInstruction::LoadSlotPrev { .. } => 0.10,
        VmInstruction::ClearSlot { .. } => 0.12,
    }
}

#[cfg(test)]
#[path = "tests/vm_tests.rs"]
mod tests;
