# T30.F21 — The VM Instruction Describes Itself

**Status**: Complete
**Last updated**: 2026-11-05
**Feature**: T30.F21
**Track**: [T30 — Core Boundaries](../../roadmaps/t30-core-boundaries.md)

## Goal

Brains run and offspring mutate exactly as today, and the genome declares once,
exhaustively over `VmInstruction`, each opcode's operands (their roles, in
field order) and its effect class. The genome's analyses, the register visitor,
the execution trace's written register, the mutation field walk, the slot
operators, the readers and the lab's walks read that declaration, so a new
opcode does not compile until it is declared and no consumer can leave it out.
This pays debt G31.

## Non-Goals

- No simulation, draw, reading or trace change: no new opcode, no operand
  change, no `VmInstruction` serde change, no reader version bump.
- The interpreter and its opcode costs (`runtime/vm.rs`), the sampler's
  `random_vm_instruction` (`mutation/vm/operators.rs`) and the server's wire
  mirror (`v3-server/src/transport/genome_wire.rs`) keep their own matches:
  each is one owner's rule per opcode (track note). Code that builds a
  named instruction (founder, motifs, `routes.rs` gate insertion, birth's
  `Halt`) is construction, not classification, and stays.
- No change to the Graph backend's analyses or to `MeshReadClass`,
  `MeshWriteClass`, `InputReference` or their consumers' outputs.
- F23's dispatch context and F24's VM-operator node lookup are not done here.

## Inputs and Invariants

Inputs: the T30 row and its Notes entry for F21 (the G31 inventory and the
byte-equal field-walk condition), G31 in `docs/architecture.md`, the
[F21–F22 design review](../../progress/readings/t30-f21-f22-design-review.md)
(rows 1, 2, 3a, D1), `038441a5d` and `0d497ec38` (the `WriteSignal` miss), and
the preparatory audit A1–A5 in the [readings](../../progress/readings/t30-f21.md),
on `5351992d8`. F21 has no dependency. F23 edits `runtime/traced_vm.rs`, F24
`mutation/vm/operators.rs` and F25 `neighborhood/drives.rs` (its Graph path);
concurrent sessions reconcile those files at integration.

Prior art: an exhaustive per-variant accessor is the compiler-checked way to
attach facts to a Rust enum (Cranelift's `InstructionData` exposes argument
and destination accessors generated per format the same way). No dependency
fits: derive crates (`strum`, none in the workspace) name or count variants
but do not declare operand roles. A table macro in the `keyed_enum!` style
(`ledger/mod.rs:9`) would also work but is not needed: one `match` already
fails to compile on a new variant.

**The declaration.** Roles: `RegisterWrite`, `RegisterRead`, `SlotRegister`
(a register read whose value addresses shared memory), `Constant`,
`InputReference`, `InputSubIndex`, `JumpOffset`, `MemorySlot` (an immediate
shared-memory slot), `PayloadSlot`, `ActionParamField`, `VoteSink`,
`SignalChannel`, `RouteGateSlot`, `QueueParamSlot`. A role fixes the width:
`InputReference` and `InputSubIndex` are `u16`, `JumpOffset` is `i32`, the
rest `u8`. Effect classes: none, branch, terminal, input read, action-queue
read, shared-memory read (current or previous), and write, split as
`MeshWriteClass` splits it (route, action, memory, payload, signal).

| Opcodes | Operands, in field order | Effect |
| --- | --- | --- |
| `Noop` | — | none |
| `LoadConst` | `dst` RegisterWrite, `const_idx` Constant | none |
| `Move`, `Abs`, `Neg`, `Clamp01`, `Not`, `ToI32`, `ToU8`, `ToBool` | `dst` RegisterWrite, `src` RegisterRead | none |
| `Add`, `Sub`, `Mul`, `Div`, `Min`, `Max`, `CmpGt`, `CmpLt`, `And`, `Or` | `dst` RegisterWrite, `a`, `b` RegisterRead | none |
| `CmpEq` | `dst` RegisterWrite, `a`, `b`, `eps` RegisterRead | none |
| `JumpIfZero` | `cond` RegisterRead, `offset` JumpOffset | branch |
| `Jump` | `offset` JumpOffset | branch |
| `ReadInput` | `dst` RegisterWrite, `ref_idx` InputReference, `sub_idx` InputSubIndex | input read |
| `WriteInternalPayload` | `slot_idx` PayloadSlot, `src` RegisterRead | write payload |
| `WriteActionParam` | `field_idx` ActionParamField, `src` RegisterRead | write action |
| `AddVote` | `sink` VoteSink, `src` RegisterRead | write action |
| `WriteSignal` | `channel` SignalChannel, `src` RegisterRead | write signal |
| `WriteRouteGate` | `slot` RouteGateSlot, `src` RegisterRead | write route |
| `ReadActionQueueLength` | `dst` RegisterWrite | action-queue read |
| `ReadActionQueueType` | `index_src` RegisterRead, `dst` RegisterWrite | action-queue read |
| `ReadActionQueueParam` | `index_src` RegisterRead, `param_slot` QueueParamSlot, `dst` RegisterWrite | action-queue read |
| `SetPriorityBid` | `src` RegisterRead | write action |
| `Halt` | — | terminal |
| `LoadSlot` | `dst` RegisterWrite, `slot_reg` SlotRegister | shared-memory read, current |
| `StoreSlot` | `slot_reg` SlotRegister, `src` RegisterRead | write memory |
| `LoadSlotImm` | `dst` RegisterWrite, `slot_idx` MemorySlot | shared-memory read, current |
| `StoreSlotImm` | `slot_idx` MemorySlot, `src` RegisterRead | write memory |
| `LoadSlotPrev` | `dst` RegisterWrite, `slot_idx` MemorySlot | shared-memory read, previous |
| `ClearSlot` | `slot_idx` MemorySlot | write memory |

| # | Invariant |
| --- | --- |
| 1 | **One declaration.** A genome module beside `VmInstruction` holds the role and effect types and exactly two hand matches over `VmInstruction`, both exhaustive with no wildcard: the operands (each field with its role, in the enum's field order, as the table above) and the effect. The read-only and the mutable operand views come from the one operand match (for example a mutable view over a copy, `VmInstruction` deriving `Copy`, or one macro expansion), never from two hand lists. |
| 2 | **Derived predicates.** The register written is the `RegisterWrite` operand; the registers read are the `RegisterRead` and `SlotRegister` operands; an output instruction is one whose effect is a write; a terminal one is `Halt`'s effect; a shared-memory access is a shared-memory read or a memory write. `vm_register_write`, `vm_register_read_mask`, `vm_is_output_instruction`, `vm_is_terminal_instruction`, `for_each_register_ref` (and through it `remap_register_refs` and the register-count moves) and `VmInstruction::signal_channel` read the declaration and hold no opcode list. `vm_reg_bit` and `vm_jump_target` stay. |
| 3 | **Consumers derived, no wildcard classification.** Every site in audit A1–A4 reads the declaration: the trace's `written_register` is the declared write normalized by `nr`; the jump-reference repair reads `JumpOffset`; companions, mesh annotations, the sensor census, `node_bus_slots`, `functional_complexity`, `live_vm_world_reads`, `addressed_input_refs`, `reindex_input_refs_after_removal`, `writes_gate`, the input-use target, ablation and `VmReads` (which takes a `SlotRegister` read's slot from the runtime helper of invariant 7), the steering and drive vote-sink reads, and the lab's family walk, `for_each_ref_idx` and `motor_node` read the effect or the operand of the named role. Outside the declaration, the Non-Goals' three owners and construction, no non-test code matches, `if let`s or `matches!`es a `VmInstruction` variant. |
| 4 | **Field walk derived, draws byte-equal.** `mutate_one_instruction_field` takes the fields, their order and widths from the mutable operand view and nudges the selected field by its width (`nudge_u8`, `nudge_u16`, `nudge_i32`, unchanged). The selection draw is mutation's rule over the operand list: none for zero or one operand; for an all-`u8` list of `n ≥ 2`, `gen_range(0..n)` over `usize`, as `nudge_one_u8` draws today; the two mixed-width lists keep today's draws exactly, a register read and a jump offset (`JumpIfZero`) by `gen_bool(0.5)` with `true` selecting the register, and a register write, input reference and sub-index (`ReadInput`) by today's `rng.gen_range(0..3)` with its literal type (`i32`) unchanged. `has_mutable_field` is "has an operand". The slot operators select by the shared-memory effect and nudge or set the `MemorySlot` (or `SlotRegister`) operand; `paired_slot_groups` groups `MemorySlot` operands by read versus memory-write effect. |
| 5 | **Declaration agrees with the interpreter.** A proptest in `v3-core` runs any single instruction (all opcodes, any operand values, any registers and shared memory) through the VM and asserts its register changes are within the declared `RegisterWrite` register (after `nr`), its shared-memory changes occur only under a memory-write effect, and a held signal is staged only under a signal write; its assertion does not depend on which cases are drawn. |
| 6 | **No behavior change.** Every pin, `deterministic` block, work counter, trace, `input-use` reading, census, annotation and lab output is identical to `5351992d8`'s; a moved pin is a defect, never a re-pin. A characterization test, written and passing on the parent before the walk changes, pins for every opcode over fixed seeds the instruction `mutate_one_instruction_field` and the slot operators produce and the generator's next draw after it, and passes unchanged afterwards. |
| 7 | **One register-indirect slot address.** Runtime owns one helper for a `SlotRegister` operand's shared-memory slot, today's `(regs[nr(slot_reg, reg_count)] as i64).rem_euclid(16)` exactly; `LoadSlot` and `StoreSlot` in `runtime/vm.rs` and `VmReads::before_instruction` (`input_use/reads.rs:58`, a copy since `a0939c050`) call it. |

## Architecture

Section 3 gives the genome "genome structure … deterministic analysis"; the
VM instruction set and its operand and effect declaration are genome
structure, and the plan commit names them in that row of
`docs/architecture.md`. Consumers above the genome (mutation, runtime, readers,
`v3-lab`) already import it, so no import crosses the section 3 order.
`mutation` keeps its draws (rule 4): it reads the operand list and owns the
selection rule (invariant 4). Runtime keeps execution and opcode costs, the
owner's own rule per opcode; invariant 5 binds the declaration to it, since
the trace now reads the genome's declaration where it kept its own list. The
server keeps its wire mirror (section 2). The feature pays G31 and the closure
deletes its line; it changes no boundary.

## Telemetry

Not applicable: the feature adds no signal, counter or configuration value,
and every trace, annotation, census and exported reading is unchanged
(invariant 6).

## Verification Plan

**Question.** F21 claims each opcode's operands and effect are declared once
with no behavior change; a gate `deterministic` block or work counter that
differs from the epoch, a moved pin or characterization draw, a changed
reading, trace or lab output, or a compute regression from the derived
analyses would show it wrong.

| Check | Declared | Reason |
| --- | --- | --- |
| Benchmark profiles | `gate` | The mutation field walk and the birth-time analyses (liveness, reachability-side annotations, census) are rebuilt on the declaration, and the gate's deterministic blocks and work counters are the cheapest reading of a draw-stream or cost change; no population reading is in question. |
| Slow tests (`make rust-test-slow`) | `run` | The change edits `crates/v3-lab` (`readings.rs`, `ladder/track.rs`), whose end-to-end runs are in the slow tier. |

## Implementation Tasks

- [x] Characterization first: the field-walk and slot-operator draw pins of
  invariant 6, passing on the parent before any production edit.
- [x] Genome: the declaration module, its role and effect types and the two
  exhaustive matches (invariant 1); the invariant 5 proptest.
- [x] Genome consumers: `analysis.rs`, `genome/mod.rs`, `vm_edit.rs`,
  `companions.rs`, `mesh_annotations.rs`, `sensor_analysis.rs`, `node_edit.rs`,
  `routes.rs` (invariants 2–3, audit A1–A3).
- [x] Mutation: the derived field walk, `has_mutable_field` and the slot
  operators (invariant 4, audit A4).
- [x] Runtime: `written_register` (invariant 3, audit A1); the slot-address
  helper (invariant 7, audit A5).
- [x] Readers: `input_use/consumers.rs`, `input_use/reads.rs`, `steering.rs`,
  `drives.rs` (invariant 3, audit A2–A3).
- [x] `v3-lab`: the family walk, `for_each_ref_idx`, `motor_node` (invariant 3).
- [x] Close: delete G31 from `docs/architecture.md` section 5.

## Verification

- [x] Focused tests: viability first, then `cargo test` for `v3-core`,
      `v3-lab`, `v3-server` and `v3-cli`, the invariant 5 proptest among
      them; counts in the readings.
- [x] Characterization pins pass on the parent and unchanged on the final
      code (invariant 6); commits named in the readings.
- [x] No wildcard classification: a search for `VmInstruction::` in non-test
      code lists only the declaration, the three Non-Goals owners and
      construction sites (invariant 3); the listing is in the readings.
- [x] Pins unchanged: `git diff 5351992d8 -- crates/v3-cli/src/bench/census_pins.rs` empty.
- [x] `make rust-test-slow` -> exit 0 at the tested commit `e63b9ea7f` after the rebases onto T30.F25, T30.F23 and T30.F24 (6 passed), in the readings.
- [x] Gate: summary at `docs/progress/features/t30-f21.json`, local raw hash
      and byte count checked, series entry points to it, no full report staged.

## Performance and Goal Impact

**Predeclaration — written before the run.** No mechanism is added. The
derived predicates replace one match per call with one match plus a scan of at
most four operands, on birth-time analyses and the mutation walk; no
measurable compute change is expected in either direction. The gate is
compared against the current epoch at the standard thresholds with no re-pin;
every `deterministic` block and all work counters are expected identical, a
differing block is a defect, and a compute regression past the threshold goes
to the spec owner, not to acceptance. No indicator can move; the goal profile
is not run (Verification Plan).

**Measured verdict.** `make bench PROFILE=gate FEATURE=t30-f21` at `b2359eed4`:
CLI exit 0 (summary `cli_exit`, source in the summary), outer exit 0 (shell
status of the make run), `severe` false, no counter flagged. Against the epoch
`t27-f02.json` and the latest closed `t33-f01.json` all nine per-creature-tick
counters have delta 0.000000%, so the deterministic work is unchanged; final
populations 636, 617, 653. Raw 195,364 bytes, sha256 `0c9302c4...9bee2b`
(local `.bench-artifacts/t30-f21/gate.json`, not staged); summary 49,522 bytes.
Wall clock (informational, not a threshold): 2,179 ms total against 441 ms in
`t33-f01` (flagged `severe` in the wall-clock comparison only, which is not
fatal); reported, not interpreted. Series entry appended to `gate-v1`.

- Summaries of the declared profiles: [gate](../../progress/features/t30-f21.json).
- Full readings: [`docs/progress/readings/t30-f21.md`](../../progress/readings/t30-f21.md).

## Success Criteria

- [x] Each opcode's operands and effect are declared once, exhaustively, and
      every audit A1–A5 site reads the declaration or the runtime helper (invariants 1–4, 7).
- [x] The declaration agrees with the interpreter (invariant 5).
- [x] Every pin, draw, reading and output equals `5351992d8`'s and the gate
      shows no cost change (invariant 6).
- [x] G31 is deleted from `docs/architecture.md`.

## Notes for AI Agents

- Decision: the spec owner ran as Opus 5.5 at effort high in place of the Fable definition; source: the user's /goal command in the orchestrating session, 2026-11-05 ("one usage override (user, 2026-11-05): spawn roadmap-spec-owner with model opus and effort high in place of its Fable definition").
- Decision: in-feature refactors A1–A5 of the [audit](../../progress/readings/t30-f21.md) are this feature's scope; each maps to an Implementation Task above.
- Decision: the field walk's selection draw is mutation's rule over the operand list (rule 4: mutation samples); the two mixed-width lists keep today's draws because T30 rows leave draw streams unchanged, and a new opcode gets the generic draw.
- Decision: the gate's wall-clock `severe` reading (2,179 ms against `t33-f01`'s 441 ms) is host load, not feature cost: load average 76 during the run, with another session's t33-f03 benchmark at 384% CPU and a t30-f24 test binary running; all nine deterministic work counters equal the epoch's, and those are what the thresholds and the predeclaration judge.
- Decision: the final review's design-lens P1 (a new `vm_isa` ↔ `mesh_annotations` import cycle) and three P2s (fixture opcode coverage, a duplicate slot test genome, the override Decision's source) were fixed in one remediation pass at `b2359eed4`; no review finding is deferred.
- Cost: /usage totals not collected; implementer passes 3 (build, self-review, remediation), 2 advisor consults each; spec-owner resumes after Plan 0; Codex challenge rounds 2, final verdict ready; final review findings: correctness P2 ×1, design P1 ×1, code health P2 ×2.
