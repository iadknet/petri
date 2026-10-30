# T30.F05 — Genome Owns Its Analysis

**Status**: Complete
**Last updated**: 2026-10-29
**Feature**: T30.F05
**Track**: [T30 — Core Boundaries](../../roadmaps/t30-core-boundaries.md)

## Goal

Offspring mutate exactly as before, with every random choice drawn by
mutation and every structural fact read from the genome's own analysis.
Route resolution, VM jump targets, the genome validity check and the program
and route edits mutation applies today become genome operations in named
`genome/` submodules; mutation keeps every draw, in today's order, and
passes its choices in. The test-only `VmOperator::random` and
`TopologyOperator::random` samplers are gone. Every pin, deterministic block
and existing test value is identical to main's; any that moves is a defect.

## Non-Goals

- Making `CreatureGenome.nodes` private, and the single-field route writes
  that remain in `mutation/topology/routing.rs` (`RetargetNodeTarget`,
  `RemoveRouteTarget`, `SwapRouteTargets`, `MutateGateBias`): T30.F17 (G28).
- The engine's `tracked_before` clone and operator edit reports: T30.F11.
- Removing either gate check (see the Decision below), loading-time
  validation in core, or any change to which genomes the gate rejects.
- Moving value-sampling helpers (`random_vm_instruction`,
  `mutate_one_instruction_field`, `random_graph_source`, the blank-backend
  draws) or the candidate enumerations that feed a draw
  (`local_destinations`, `feedback_destinations`) out of mutation.
- Any wire type, benchmark schema, operator key or frontend change.

## Inputs and Invariants

Inputs: the T30 row and its F05 Notes entries (user 2026-10-27: gate,
G23 edits, samplers; user 2026-10-29: named `genome/` submodules), the
[F10–F12 design review](../../progress/readings/t30-f10-f12-design-review.md)
finding 3, `docs/architecture.md` rules 1, 4 and 5 and debts G2, G12, G15
and G23, the [F10 spec](t30-f10-one-operator-catalog.md) (the engine's one
selection path and `select_weighted_index`), and the code on `8c0e8ab09`.
Code sites, options weighed and the preparatory audit (A1–A9):
[readings](../../progress/readings/t30-f05.md).

Invariants:

1. **Named submodules.** The moved code lives in three new modules, not in
   `genome/mod.rs` (which gains only their `mod` lines):

   | Module | Owns |
   | --- | --- |
   | `genome/vm_edit.rs` | `VmEditError`; `SpliceInstruction` (instruction plus source provenance); splice and single-instruction insertion with jump-reference repair; the register-reference visitor and register remap; the register-count moves predicate and resize with canonicalization modulo the old width; the dormant-tail copy (conditional `Halt` guard, copied-instruction provenance); the remapped block copy |
   | `genome/routes.rs` | `RouteEditError`; the effective gate score and gated route resolution over a target list and a `[f32; MAX_GATE_SLOTS]` score array (out-of-range slot scores 0.0, argmax, earliest entry kept on ties and all-NaN); the static incumbent (resolution under zero scores); `lowest_unused_slot`, `writes_gate`, `free_gate_slot`, `losing_bias`; the gate write; the pass-through detour node; the route-branch, feedback-route and splice-node compositions |
   | `genome/validity.rs` | `GenomeValidityError` and `CreatureGenome::validate`: empty node list, then duplicate node id, then `validate_graph` on every node in index order, the first failure returned with its node index |

   `vm_jump_target` (today's `runtime::vm::jump_target`) and
   `vm_is_terminal_instruction` join the `vm_*` facts in
   `genome/analysis.rs`. Each new module's tests live in
   `genome/tests/<module>_tests.rs`.

2. **Draws stay in mutation, in order.** Each operator below draws exactly
   what it draws today, in the same order and ranges, before or between the
   genome calls that replace its inline writes; an early `Err` that drew
   nothing today draws nothing.

   | Operator | Mutation draws (in order) | Genome call |
   | --- | --- | --- |
   | `VmCopyGeneBackwardSlice` / `ForwardSlice` | anchor: output instructions (resp. register writers) in index order, `gen_range(0..len)`; none → `NoApplicableTarget` | `vm_backward_slice` / `vm_forward_slice`, then the dormant-tail copy |
   | `VmRegisterCountMutation` | `gen_bool(0.5)` only when both moves exist | moves predicate, resize |
   | `VmCopyInstructionBlock` | block size, start | dormant-tail copy |
   | `VmCopyInstructionBlockRemapped` | block size, start, register offset, insert point | remapped block copy |
   | instruction insert, replace, delete, motifs | unchanged | splice or insertion |
   | `AddRouteTarget` | selection; gate source (VM: `NoApplicableTarget` when `register_count == 0`, else `src` in `0..register_count`; Graph: `random_graph_source`); new id; detour backend `gen_bool(0.5)` | route-branch composition (target at the lowest free slot with the old target's bias, detour to the old successor, gate write) |
   | `AddFeedbackRoute` | selection; gate source; destination from `feedback_destinations` | feedback-route composition (gate write, target at the free slot with the losing bias) |
   | `SpliceNode` | selection, position, new id, detour backend | splice-node composition (detour appended, target rewritten to it) |

   The genome compositions validate their inputs and return the
   `InheritanceMapping` today's code composes (`detour.after(&gate_write)`
   for a branch, `InheritanceMapping::within` for a feedback route, the
   append's mapping for a splice). Mutation's eligibility predicates read
   the genome's slot and gate facts, so a node eligible today is eligible
   after, and no composition rejects a choice mutation's eligibility and
   draws admit except where today's code returned `Err` at the same point.

3. **Errors.** `VmEditError` and `RouteEditError` name their failures; mutation
   maps every variant to `MutationSkipReason::NoApplicableTarget`, today's
   reason at each site. Nothing in `genome/` names `MutationSkipReason`.

4. **The gate.** `apply_gated` keeps its snapshot, runs
   `genome.validate()` after every applied event of the four brain domains,
   and restores the
   snapshot on any `Err`, the operator's or the check's; node-list errors
   map to `ParseabilityViolation`, a graph error to
   `GraphInvariantViolation`, as today. Operators that rely on the restore
   (`add_bundle`/`add_sensor` errors, `RetargetBundle`'s skip after its
   draws) keep their draws in order. `creature/parseability.rs` is deleted;
   every test that called `ParseabilityGate::validate` calls
   `CreatureGenome::validate`. Body events keep bypassing the gate
   (`apply_mutations_on_units` applies them by gene, never rejected). The
   lab's `GenomeFile::load` keeps its own graph-only policy over the
   genome-owned `validate_graph`, unchanged.

5. **Runtime and readers read the genome.** `runtime/mesh.rs` resolves each
   applied route with the genome's resolver over `route_gates.scores`;
   `runtime/traced_mesh.rs` takes each trace entry's effective score from
   the genome's effective-score function; `runtime/vm.rs` jumps through
   `vm_jump_target`; `neighborhood/mesh_execution.rs` reads the static
   incumbent. `RouteGateMap` stays runtime state; `runtime/routing.rs` loses
   the resolver and its tests (they move to `genome/tests/routes_tests.rs`).
   Hot-path functions keep `#[inline]`.

6. **No randomness in the genome.** `vm_backward_slice_random` and
   `vm_forward_slice_random` are deleted and no non-test file under
   `genome/` imports `rand`.

7. **Samplers.** `VmOperator::random`, `TopologyOperator::random`, their
   `WORKAROUND(T30.F05)` markers and both `TOTAL_WEIGHT` constants are
   deleted. `vm_weighted_random_favors_refinement`,
   `topology_weighted_random_favors_refinement` and
   `change_entry_node_is_a_rare_topology_draw` draw through the engine's
   `select_weighted_index` (made visible within `mutation`) over
   `BrainDomain::catalog()` weighted by `BrainOperator::weight` under
   `MutationConfig::default()`, keeping their thresholds; the base-weight
   total of 221 is asserted as the sum of `TopologyOperator::weight()` over
   `ALL`.

8. **Behavior preserved.** The draw-stream hash
   (`engine/draw_stream_tests.rs`, `11_864_597_453_733_620_729`),
   `tests/reproducibility.rs`, `tests/viability.rs` and every existing
   assertion pass unchanged; tests move with their code, none is deleted
   or ignored; the four tests of the deleted `*_random` functions become
   mutation tests of the anchor draw (no candidate skips without a draw; a
   valid program copies a slice).

## Architecture

Owners touched: the genome gains route resolution, the jump target, the
validity check and the program and route edits (its row: "edits that
validate and return their effects on inherited values; deterministic
analysis"); mutation keeps supply and every draw (rule 4); runtime and the
`neighborhood/` readers call the genome's resolver and jump target, an
import down the order. Debts
paid: G2 (`mutation` no longer imports `runtime::routing` or
`runtime::vm`), G12, G15 and G23; their rows in section 5 and their lines
in `scripts/architecture-debts.txt` are deleted. Shared rules changed in
place: route resolution (owner now `genome/routes.rs`; applied by
`runtime/mesh.rs:437`, interpreted by `runtime/traced_mesh.rs:341`,
`mutation/topology/routing.rs:28` and `neighborhood/mesh_execution.rs:171`),
the jump target (`runtime/vm.rs:370,375` and the reference repair), and
validity (`mutation/engine/mod.rs:527`); every one
reads the owner's function, with no separate policy. No boundary changes,
so the desired state in `docs/architecture.md` is unchanged. G28 remains:
the new compositions are `CreatureGenome` methods, which shrinks T30.F17's
writer list, and the four single-field route writes stay for F17.

## Telemetry

Not applicable: no signal, counter or record changes, and every run is
byte-identical.

## Verification Plan

**Question.** F05 claims route resolution, jump targets, the gate and the
program and route edits can move into the genome, and the slice anchors
into mutation, without moving a draw, a skip reason or a deterministic
block; a changed draw-stream hash, a failed reproducibility or viability
test, a differing gate block or a gate compute regression past its
threshold on the route and jump hot paths would show it wrong.

| Check | Declared | Reason |
| --- | --- | --- |
| Benchmark profiles | `gate` | The track's verification note declares each row gate with pins unchanged; the gate's deterministic blocks are the byte-identity reading and its compute threshold the cost reading for the route-resolution and jump calls inside cognition, in seconds; no population reading is in question. |
| Slow tests (`make rust-test-slow`) | `not run` | No file under `crates/v3-lab` changes, the workflow's only trigger for the tier; the lab reaches the moved code only through mutation, whose draws invariant 8's pins cover. |

## Implementation Tasks

- [x] 1. `genome/validity.rs` with its tests (moved from
      `creature/parseability.rs` plus a graph-failure case); `apply_gated`
      calls it; delete `creature/parseability.rs`; switch
      the test callers (invariant 4).
- [x] 2. `vm_jump_target` and `vm_is_terminal_instruction` in
      `genome/analysis.rs`; runtime and mutation call them; the slice
      anchors drawn in mutation and the `*_random` functions deleted
      (invariants 2 and 6).
- [x] 3. `genome/vm_edit.rs` (invariant 1) with the splice, register-count
      and copy tests moved from `mutation/vm/tests.rs` and
      `runtime/tests/vm_execution.rs`'s imports pointed at it; the VM
      operators call it and map `VmEditError` (invariants 2 and 3).
- [x] 4. `genome/routes.rs` (invariant 1) with the resolver and slot-fact
      tests moved from `runtime/routing.rs`, `mutation/topology/routing.rs`
      and `f15_tests.rs`/`f29_tests.rs` (`static_incumbent`,
      `losing_bias`); the three compositions; `routing.rs`,
      `structural.rs`, `birth.rs`, runtime and `mesh_execution.rs` call it
      (invariants 2, 3 and 5).
- [x] 5. Delete the two samplers, their markers and `TOTAL_WEIGHT`; rewrite
      the three distribution tests (invariant 7).
- [x] 6. Delete G2, G12, G15 and G23 from `docs/architecture.md` section 5
      and their lines from `scripts/architecture-debts.txt`.
- [x] 7. `make check`; at close, the gate profile.

## Verification

- [x] Invariants 1, 4 and 5: `scripts/architecture-check.mjs` passes (in
      `make check-docs`) with the G2 and G12 lines deleted;
      `grep -rnE "runtime::routing::resolve_gated_route|runtime::vm::jump_target|creature::parseability|ParseabilityGate|mutation::vm::(splice|insert_new|SpliceInstruction)" crates`
      is empty, test files included.
- [x] Invariant 6: `grep -rlnE "rand::|extern crate rand" crates/v3-core/src/genome`
      lists only test files.
- [x] Invariant 7: `grep -rnE "WORKAROUND\(T30.F05\)|fn random\(|TOTAL_WEIGHT" crates/v3-core/src/mutation`
      is empty.
- [x] Invariant 8, tests: `cargo test -p v3-core --test viability`
      (30 passed), `--test reproducibility` (4 passed),
      `cargo test -p v3-core draw_stream` (2 passed, hash unchanged, pin
      file unedited) and `cargo test -p v3-core --lib` (2,275 passed,
      3 ignored as on main) pass; `cargo fmt --all --check`,
      `cargo check --workspace --all-targets` and `make rust-clippy` are
      clean.
- [x] Invariant 8, `make check`: exits 0 with no newly ignored test. Exit 0 at tested commit a981e04f0.
- [x] Gate profile: summary at `docs/progress/features/t30-f05.json`,
      deterministic blocks equal to the epoch, raw hash and size in the
      readings, series entry added, no full report staged.
- [x] Slow tier: `Not run: Verification Plan`.

## Performance and Goal Impact

**Predeclaration — written before the run.** No cost-bearing change: the
resolver and the jump target are the same inlined arithmetic called from
the genome, the gate does the same checks in the same order, and the
moved edits do the same work. Expected compute cost: none measurable. The
gate is compared against the current epoch at the standard thresholds with
no re-pin; every deterministic block is expected identical, a differing
block is a defect, and a compute regression past the threshold goes to the
spec owner, not to acceptance. No indicator can move; the goal profile is
not run (Verification Plan).

**Measured verdict.** Quiet-host gate rerun at `f13c0a736` (feature code
unchanged since `8ce64bbad`), replacing a first run invalidated by host
contention: `make bench PROFILE=gate FEATURE=t30-f05`, CLI exit 0, outer exit
0, `severe` false against the t29-f02 epoch, no re-pin. All nine work counters
and the whole `deterministic` block equal the epoch (delta 0.000000%). Wall
clock 0.002834 ms per creature-tick against 0.002698 (+5.03%, level ok). The
predeclaration holds: no measurable cost. Raw hash, sizes and the superseded
first reading are in the readings.

- Summary: [gate](../../progress/features/t30-f05.json).
- Full readings: [`docs/progress/readings/t30-f05.md`](../../progress/readings/t30-f05.md).

## Success Criteria

- [x] Non-test `mutation` code imports nothing from `runtime`, the genome draws no
      randomness and holds the validity check, and the program and route
      edits mutation applied are genome operations in `genome/vm_edit.rs`
      and `genome/routes.rs`.
- [x] The test-only samplers are gone and their tests draw through the
      engine's sampler.
- [x] The draw-stream hash, `tests/reproducibility.rs` and the gate's
      deterministic blocks are identical to main's; `make check` passes.

## Notes for AI Agents

- Decision: neither gate check is removed. The check covers the node list
  and every node after every applied brain event, while `genome/node_edit.rs` guards only
  the sensor and bundle edits that call it, so no check is shown redundant
  (row note: "F05 removes only the checks shown redundant").
- Decision: the preparatory audit's nine rows (A1–A9) are all
  `in-feature`; A3 (`SpliceNode`'s detour composition) and A5 (the trace's
  copy of the score rule) are duplicates of rules this feature moves and go
  with them. The lab loader's graph-only check is a different acceptance
  policy, not a copy of the gate, and stays.
- Deferred: the retained markers `WORKAROUND(T30.F17)` at
  `crates/v3-core/src/genome/mod.rs:250` (public `nodes`) and
  `WORKAROUND(T30.F11)` at `crates/v3-core/src/mutation/engine/mod.rs:61`
  (whole-genome clone diffed per event) are paid by T30.F17 and T30.F11;
  this feature neither adds nor widens them (code-health lens P3).
- Cost: /usage totals not collected (user command); implementer 2 passes, advisor consults 2 and 2; spec owner resumed once after Plan (gate wall-clock ruling); Codex challenge 2 rounds, final verdict ready; reviewers lens1 0, lens2 0, lens3 1 P3 (adopted as a Deferred note); gate run twice, the first invalidated by host contention from a concurrent session's test binary. Run used Opus at effort high for the spec owner and advisor in place of Fable (user, 2026-10-29).
