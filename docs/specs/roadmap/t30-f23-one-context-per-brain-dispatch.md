# T30.F23 — One Context per Brain Dispatch

**Status**: Complete
**Last updated**: 2026-11-05
**Feature**: T30.F23
**Track**: [T30 — Core Boundaries](../../roadmaps/t30-core-boundaries.md)

## Goal

Brains run, spend energy and learn exactly as before, and every node dispatch
reads one runtime-owned dispatch context in place of the inputs the mode
trait, its four execution modes and both backends now take as separate
parameters. A new input the mesh loop hands to a dispatch is then one
field of that context plus the code that reads it, and a new decision-state
input is written once in the one `ResolveCtx` constructor, with no mode or
backend signature edited for either.

## Non-Goals

- No change to execution order, energy charges, rounding, learning, traces,
  counters or draws: every pinned value, trace and reading stays byte-equal.
- The tick entry points (`execute_creature_mesh`, `execute_creature_mesh_traced`,
  `execute_creature_mesh_budgeted`, `execute_creature_mesh_impl`) keep their
  parameters: they take the creature's own state for a whole tick, not one
  dispatch's, and the mesh loop builds the dispatch context from them. A new
  value held by the creature still enters through them and its callers.
- The hop and graph observation callbacks (`MeshExecutionMode::record_hop`,
  `GraphTracer::on_node_eval`) and the Graph's source-resolution and effect
  helpers keep their argument sets (see the allowance table).
- No new execution mode, backend, opcode or input. `docs/architecture.md`
  is unchanged.
- T30.F21's VM instruction declaration is not part of this row; both rows
  edit `runtime/traced_vm.rs` (below).

## Inputs and Invariants

Source of truth: the [T30 row and its F23 note](../../roadmaps/t30-core-boundaries.md)
(user, 2026-11-04, answering the review's `step-back:` SB1: "Add T30.F23")
and the code at `5351992d8`. The audit table and prior-art scan are in the
[readings](../../progress/readings/t30-f23.md) (A1–A3).

Today each node dispatch receives the node, its index, the upstream slots,
energy, energy consumed, shared memory and its previous tick, the Graph
runtime state, sensors, the runtime config and the side outputs as separate
arguments: `MeshExecutionMode::execute_node` (`runtime/mesh.rs`) and its
impls `UntracedMeshExecution`, `ObservedMeshExecution` (`mesh.rs`),
`RecordingMeshExecution` (`runtime/traced_mesh.rs`) and the input-use
reader's `ReadRecording` (`neighborhood/input_use/reads.rs`, which calls
both backends' shared implementations directly); `execute_vm_node`,
`execute_vm_node_impl` (`runtime/vm.rs`), `execute_vm_node_traced`
(`runtime/traced_vm.rs`); `execute_graph_node`, `execute_graph_impl`
(`runtime/cgp/execute.rs`) and `execute_graph_node_traced`
(`runtime/cgp/traced.rs`).

1. **One dispatch context.** `runtime` owns one context type, borrowed for
   one dispatch and built by `execute_creature_mesh_impl` once per hop from
   the values it holds today. It carries the dispatch's reads (sensors,
   runtime config, upstream slots, previous-tick shared memory, energy
   consumed so far) and its per-tick accounts (energy, shared memory, side
   outputs). The node (its backend definition and input references), its
   index, the Graph runtime state and every trace sink or tracer stay
   outside it, as the backends' own state.
2. **Every dispatch takes it.** `MeshExecutionMode::execute_node`, its four
   impls, and the six backend functions above take the context in place of
   those parameters; none of those eleven functions also takes one of the
   context's members separately. The trace's `decision_inputs` (`traced_mesh.rs`) reads the
   same context.
3. **One `ResolveCtx` constructor** (audit A2). The three dispatch-time
   `ResolveCtx` literals (`vm.rs` `ReadInput`, the Graph visit context in
   `cgp/execute.rs`, `decision_inputs`) are built by one runtime function
   from the dispatch context and the site's own energy figures (the VM's
   effective energy and its consumed-plus-debt, the Graph's energy after the
   visit charge, the trace's pre-dispatch values), so a field added to
   `ResolveCtx` is written in one constructor. The Graph's context stays live
   while its effects pass writes the surfaces, shared memory and the
   shared-memory write counter, so the constructor borrows only side-output
   fields the dispatch does not write; T19.F05's rule holds (nothing commits
   mid-dispatch, so every read in a dispatch sees one decision state).
   `ResolveCtx` literals in tests may stay.
4. **One Graph guard** (audit A3). `execute_graph_node_traced` stops
   repeating `execute_graph_impl`'s `enters_visit` guard. A trace's retained
   capacity counts against the recording byte budget (`trace/size.rs`
   `graph_heap`, read by `RecordingMeshExecution::record_hop`), so
   `RecordingTracer` reserves its pass buffer when the first pass starts
   rather than at construction: a non-entering visit's trace then owns no
   buffer, as today's literal, and an entered visit's capacities are
   today's. Every trace's `heap_bytes()` is unchanged.
5. **Behavior and output.** Every `MeshOutput`, `ComputeCostReport`, work
   counter, energy observation, `MeshHopTrace`, `VmTrace`, `GraphTrace`,
   input-use read set, learned value and draw is unchanged. No test assertion
   or pinned value changes; tests change only how they call a backend.
6. **Allowances.** The ten allowances the context removes are deleted; the
   thirteen the table keeps remain, each for the reason given. A function
   the change leaves with more than clippy's seven arguments is a defect,
   not a new allowance.

| Allowance site (23 today) | After F23 | Reason |
| --- | --- | --- |
| `mesh.rs` `execute_node` (trait, `UntracedMeshExecution`, `ObservedMeshExecution`), `traced_mesh.rs` `RecordingMeshExecution::execute_node` | deleted (4) | invariant 2 |
| `vm.rs` `execute_vm_node`, `execute_vm_node_impl`; `traced_vm.rs` `execute_vm_node_traced` | deleted (3) | invariant 2 |
| `cgp/execute.rs` `execute_graph_impl`, `execute_graph_node`; `cgp/traced.rs` `execute_graph_node_traced` | deleted (3) | invariant 2 |
| `mesh.rs` `execute_creature_mesh`, `execute_creature_mesh_impl`; `traced_mesh.rs` `execute_creature_mesh_traced`, `execute_creature_mesh_budgeted` | kept (4) | tick entry points over the creature's state (Non-Goals) |
| `mesh.rs` `MeshExecutionMode::record_hop`, `traced_mesh.rs` `RecordingMeshExecution::record_hop` | kept (2) | a hop's observation, not a dispatch's inputs |
| `cgp/tracer.rs` `GraphTracer` (`on_node_eval`) | kept (1) | a compute node's observation |
| `cgp/execute.rs` `collect_learning_inputs`; `cgp/sources.rs` `resolve_source`, `resolve_source_post_convergence`, `collect_cgp_weighted_inputs`; `cgp/effects.rs` `edges_wsum`, `apply_cgp_graph_effects` | kept (6) | per-row and per-sink evaluation inside one visit: the visit's buffers and learner beside a live `ResolveCtx`, with shared memory read as the effects pass writes it, so they take disjoint borrows the whole context cannot lend |

## Architecture

Against [`docs/architecture.md`](../../architecture.md): the change stays
inside `runtime`, which owns brain execution and its state (section 3), and
its one reader, the input-use reader (`neighborhood/`), which sits above
`runtime` and implements the runtime-owned `MeshExecutionMode` as today.
Dependencies keep pointing down; no import is added across a domain. The
shared rule it changes is how a dispatch resolves its inputs. The rule's
owner stays `runtime/inputs.rs` (the `ResolveCtx` type and `resolve_input`);
a dispatch's `ResolveCtx` is built in one place beside the context it reads,
`DispatchCtx::resolve_ctx` in `runtime/dispatch.rs`, which `runtime/vm.rs`
`ReadInput`, the Graph visit in `runtime/cgp/execute.rs` and
`runtime/traced_mesh.rs` `decision_inputs` call in place of three literals
(invariant 3). Both modules are runtime's, so the rule keeps one owner. No section 5 debt is paid or extended and no
boundary moves, so the file is not edited. T30.F21 edits
`runtime/traced_vm.rs` (`written_register`) in a concurrent session; the two
are reconciled at integration, F23 owning the function signatures there.

## Telemetry

Not applicable: no signal, config value or mechanism switch is added, and
every span, record and metric a run emits derives from execution that stays
byte-equal (invariant 5).

## Verification Plan

**Question.** This feature claims brains run, spend and learn exactly as
before at no extra compute cost while every dispatch reads one context; a
gate `deterministic` value or work counter differing from the reference, a
moved trace, input-use or census pin, or a median cognition-time ratio above
1.05 against the parent shows it wrong.

| Check | Declared | Reason |
| --- | --- | --- |
| Benchmark profiles | `gate`, plus the cognition pairs below | the dispatch hot path is rewritten with no population reading in question: the gate pins the deterministic blocks and counters, and the pairs read the gate's tick time against the parent's, as the track's verification note asks, with cognition time as the verdict reading |
| Slow tests (`make rust-test-slow`) | `not run` | no `crates/v3-lab` file changes, and no lab code calls the dispatch functions |

**Cognition pairs**, by the benchmark specialist after the gate:

| Item | Declared |
| --- | --- |
| Builds | parent `v3-cli` from a scratch `git worktree` of the merge base with `main`, outside the feature worktree (removed afterwards); feature `v3-cli` from the feature worktree; both `--release`, same toolchain |
| Workload per run | `scripts/bench-wait <v3-cli> bench --profile gate --feature t30-f23-<side> --threads 1 --telemetry off --out <scratch>/<side>-<i>.json --summary-out <scratch>/<side>-<i>-summary.json`; one thread so the per-dispatch code, not scheduling, sets the time |
| Reading | `Σ environment.phase_wall_clock_ms_per_seed[].cognition_ms` per run; pair ratio `r = feature / parent`; the tick-time ratio `environment.wall_clock_ms_total / deterministic.profile.ticks` (feature over parent) is recorded per pair beside it, without a threshold; the two sides' `deterministic` blocks must be equal (a difference is a defect) |
| Pairs | 6, order alternating pair by pair, nothing else building, testing, serving or measuring; cap 300 s of measured run time; a failed run voids its pair |
| Verdict | pass: at least 4 pairs and median `r ≤ 1.05`. Median in `(1.05, 1.10]` after 6: extend alternating to 12 pairs or the cap, pass when the final median is `≤ 1.05` with at least 8 pairs. Fail: one remediation pass by the implementer, then one rerun; a second fail is a user blocker. Inconclusive (under 4 pairs, or an extension under 8 at the cap): rerun once when the host's 1-minute load has been below 10 for 60 s; a second inconclusive is a user blocker, never a waiver |

## Implementation Tasks

- [x] Runtime: the dispatch context type and its per-hop construction in
  `execute_creature_mesh_impl` (invariant 1, audit A1).
- [x] Runtime: the mode trait, `UntracedMeshExecution`,
  `ObservedMeshExecution`, `RecordingMeshExecution` and `decision_inputs`
  take it (invariant 2).
- [x] Runtime: the VM backend (`execute_vm_node`, `execute_vm_node_impl`,
  `execute_vm_node_traced`) and the Graph backend (`execute_graph_node`,
  `execute_graph_impl`, `execute_graph_node_traced`) take it (invariant 2).
- [x] Runtime: one `ResolveCtx` constructor for the three dispatch sites
  (invariant 3, audit A2); the traced Graph wrapper's guard removed, the
  tracer's pass buffer reserved at the first pass (invariant 4, audit A3).
- [x] Readers: `ReadRecording::execute_node` takes the context (invariant 2).
- [x] Tests: every direct backend call passes a context; no assertion or
  pinned value edited (invariant 5).
- [x] Delete the ten allowances; the thirteen kept match the table
  (invariant 6).

## Verification

- [x] Focused tests pass: `cargo test -p v3-core --test viability` (first),
      `cargo test -p v3-core`, `cargo test -p v3-core --features
      telemetry-seams --lib` and `cargo test --workspace` -> counts in the
      readings' Build verification.
- [x] `cargo fmt --all --check`, `make rust-clippy`, `make clone-check` and
      `cargo check --workspace --all-targets` clean; `grep -rn
      too_many_arguments crates/v3-core/src/runtime` lists exactly the
      thirteen kept sites.
- [x] Pins unchanged: `git diff <merge base> -- crates/v3-cli/src/bench/census_pins.rs`
      empty; no test file's expected value changes.
- [x] Trace size: `runtime::cgp::f04_tests::traced_graph_visit_heap_bytes_are_pinned`
      (feature `telemetry-seams`) pins `heap_bytes()` at 0 for a
      non-entering visit, 10,428 for an entered two-node visit and 168 for
      the same visit exhausting at its charge (invariant 4); it passes on
      the parent and on the feature.
- [x] Gate: summary at `docs/progress/features/t30-f23.json`, local raw
      hash and byte count checked, series entry points to it, no full
      report staged.
- [x] Cognition pairs: per-pair table and verdict in the readings.

## Performance and Goal Impact

**Predeclaration — written before the run.** A refactor with no mechanism
and no natural analog to name. Expected cost: none; the context is a
struct of borrows built once per hop, and the untraced dispatch path is
inlined as today. Reference: the gate's selected reference, the last
measured closure's summary; thresholds: the gate's own. Expected direction:
every work counter and `deterministic` value identical (0.000000%); the
cognition pairs' median ratio at most 1.05 against the parent under the
method above. No indicator can move; nothing is re-pinned.

**Measured verdict.** Pass. Gate (`make bench PROFILE=gate FEATURE=t30-f23`,
outer exit 0, CLI exit 0): `severe` false against `t27-f02.json` and
`t33-f01.json`, every work counter and `deterministic` value 0.000000%
different, nothing re-pinned. Cognition pairs (6, alternating, 12 runs all
exit 0, `deterministic` blocks equal in every pair): median cognition ratio
1.0422 against the parent `5351992d8`, within 1.05, so no extension; the
gate's tick-time ratio, recorded without a threshold, has median 1.0392.
Per-pair table in the readings.

- Summary: [gate](../../progress/features/t30-f23.json).
- Readings: [`t30-f23.md`](../../progress/readings/t30-f23.md).

## Success Criteria

- [x] Every node dispatch, in every execution mode and both backends, reads
  one runtime-owned context, and the three dispatch-time `ResolveCtx`
  literals are one constructor.
- [x] Brains run, spend energy and learn exactly as before: gate counters
  and `deterministic` blocks equal to the reference, every trace and pin
  unchanged, and cognition time within the declared ratio of the parent.

## Notes for AI Agents

- Decision: scope is the T30 row's F23 note (user, 2026-11-04, "Add
  T30.F23"); the note's "the spec says which of the 23 remain and why" is
  the allowance table under invariant 6.
- Decision: the context is `runtime/dispatch.rs` `DispatchCtx`, passed by
  value to each dispatch; the one `ResolveCtx` constructor is
  `DispatchCtx::resolve_ctx(&mut self, energy, energy_consumed)`, which
  returns the resolve context beside `DispatchWrites` (shared memory,
  surfaces, work counters), the accounts it lends back so the Graph visit
  writes them while its context is live (invariant 3's split borrow).
- Cost: closure 2026-11-05; /usage totals not available to the orchestrator (a user command); 3 implementer passes (build, self-review, remediation) with 2, 2 and 1 advisor consults; 1 spec-owner resume after Plan; 2 Codex challenge rounds, final `ready`; final review lens1 0, lens2 0, lens3 1 P2 (remediated at 8ea410be).
