# T30.F21–T30.F25 design review

Triage of the 2026-11-04 duplicate-code review into refactor rows, and the
Codex plan-design-reviews of adding T30.F21 (one VM instruction declaration,
debt G31), T30.F22 (the lab breeds through birth's mutation step), T30.F23
(one dispatch context) and T30.F24 (small shared rules) to T30, G31 to
`docs/architecture.md`, the four rows to the master priority order after
T33.F03, and all four to the remaining mechanisms' dependency roots. Not a
feature reading.

- **Source.** User, 2026-11-04, during a DRY review that trialled jscpd
  5.4.2 (token and semantic modes) and similarity-rs overlap mode: "Anything
  we find in this session that should be a refactor should be handed off to
  a subagent for triage/adding to the roadmap." Everything below beyond
  that sentence (verdicts, grouping, ids, G31, placement) is an assistant
  proposal, except the four answers the user gave after round 1 (round 2
  below).
- **Inputs.** The tools' reports stayed in the session scratchpad (outside
  the repository, under the telemetry commit rule); each candidate was
  re-located in the code by symbol before it was judged.

## Triage

Verdicts: **row** (a deficiency whose copies must change together, paid by a
row), **in-feature** (paid inside the feature that next edits it, declared
on its row), **drop** (idiom, already paid, mandated or test-only, with the
reason). Rows F23 and F24 and the in-feature verdict follow the user's
answers after round 1.

| # | Candidate | Verdict | Reason | Lands in |
| --- | --- | --- | --- | --- |
| 1 | `vm_register_write` (`genome/analysis.rs`) vs `written_register` (`runtime/traced_vm.rs`); `vm_register_read_mask` vs `for_each_register_ref` (`genome/vm_edit.rs`) | row | One operand schema written four times; `written_register` ends in `_ => None`, so a new register-writing opcode would trace no register change | T30.F21 |
| 2 | Shared-memory read/write classification in `genome/companions.rs`, `genome/mesh_annotations.rs`, `genome/sensor_analysis.rs`, `v3-lab/src/readings.rs` | row | Same opcode facts kept by hand, three behind `_ => {}`; T27.F02's `WriteSignal` (`038441a5d`) was missed by mesh annotations' wildcard until review remediation `0d497ec38` | T30.F21 |
| 3a | `mutate_one_instruction_field` (`mutation/vm/operators.rs`) repeating the operand walk | row | A fifth copy of the operand schema; deriving it must keep today's field order so draws stay byte-equal | T30.F21 |
| 3b | `node_mut(..).expect(..)` plus `if let BackendDef::Vm` preamble, 15 operators in `mutation/vm/operators.rs` | row | Mutation-local; `applicable_indices` already selects VM nodes only, so the guard is dead-defensive and a one-function accessor removes it | T30.F24 |
| 4 | Traced vs untraced execution (`runtime/mesh.rs`/`traced_mesh.rs`, `vm.rs`/`traced_vm.rs`, `cgp/execute.rs`/`cgp/traced.rs`) | row | The premise does not hold: one loop is generic over `MeshExecutionMode`, `VmTraceSink` and `GraphTracer`, and the long token clones sit in inline test modules (from line 592 of `mesh.rs`, 404 of `traced_mesh.rs`, 324 of `cgp/execute.rs`). The residual is an 11-argument parameter list repeated in about 11 signatures (23 `too_many_arguments` allowances in `runtime/`), which `8f9c115c9`, `9e793b135` and `3b3d8f8af` each edited | T30.F23 |
| 5 | `simulation/stats.rs` `MutationValueTotals` vs `v3-server/src/state.rs` `MutationOperatorValueTotalsPayload` | drop | `docs/architecture.md` §2 requires server-owned wire types with generated TS; the mirror is the desired design, and its field-by-field mapping is the server's pattern for every payload | none |
| 6 | `neighborhood/input_use/mod.rs` vs `mutation_effects/mod.rs` `observe` setup; `v3-cli/src/bench/input_use.rs` vs `mutation_effects.rs` | row (core); drop (CLI) | input_use already reuses mutation_effects' contexts, `Extension`, `CohortParent` and `WorldInputs`; the repeated part is a ~35-line prologue (one-event config, recorded contexts, extinction message, founder cohort). The CLI `cohort_block`s project different readings into different blocks | T30.F24 |
| 7 | v3-lab `apply_mutations_in` in `campaign.rs` `breed` and `readings.rs` `mutants` (a third call, `campaign.rs:1304`, is test-only, corrected by review F-I1); `summary.rs` `Events::add` vs `ladder.rs` `add_keyed` | row | The lab re-assembles birth's mutation call by hand and skips the body clamp `creature/birth.rs` runs after it; `neighborhood/births.rs` `per_birth_result` does the same (review F2); a core change from lab work is barred by the lab contract, so it is a row | T30.F22 |
| 8 | `neighborhood/drives.rs` vs `ring_rules.rs` | drop | T30.F13 paid the shared threshold (`PATH_WEIGHT_FLOOR`); what remains is a one-line `carries` predicate and the census `observe` signature, with different reductions | none |
| 9 | `sensors/reducers.rs` creature scan in `reduce_occupancy` and `rank_nearby_creatures` | row | Two copies of "a visible other creature" (skip the own cell, skip the observer id); stable, two sites, one file | T30.F24 |
| 10 | Action preambles in `simulation/actions/giving.rs`, `predation.rs`, `reproduction.rs` | drop | Give and steal already share `exchange_intensity`, `pay_exchange_effort`, `neighbour_creature` and `exchange_amount`; the long clones are `make_sim` test fixtures (item 14) | none |
| 11 | Operator scaffolding across `mutation/graph`, `input_ref`, `topology`, `vm` | drop | Each domain's operators are a closed enum whose behavior lives in its module (architecture rule 3); T30.F10 paid the catalog and dispatch copies | none |
| 12 | CLI/telemetry startup in `v3-cli/src/main.rs`, `v3-lab/src/cli.rs`, `v3-server/src/bin/server.rs` | drop | The cited regions are one telemetry-flag test copied into three binaries; production resolution is already `v3_telemetry::resolve_switch` | none |
| 13a | `patterns/{lines,noise,spiral,star}.rs` bounds check and point tail | row | Unchanged since `d96cce7df`; small | T30.F24 |
| 13b | `v3-server/src/http/paint.rs` vs `pattern.rs` | row | A two-site lock-and-running-state guard | T30.F24 |
| 13c | `transport/view_assembler.rs` food-plane walk in detail and overview payloads | row | Two walks of the plane-major layout `query/cache.rs` writes; one iterator beside the planes keeps the layout in one place | T30.F24 |
| 13d | `v3-telemetry` `trace.rs` vs `windows.rs` `identity` | row | The run-identity attributes both span kinds carry are written twice; a new identity attribute must reach both | T30.F24 |
| 13e | `v3-cli/src/bench/comparison.rs` `default_gate_references` vs `world_set_references` | drop | A four-line prologue; the gate has no epoch check by design | none |
| 13f | `mutation/topology/routing.rs` add-route tails | drop | Reported low value; the shared part is the operator contract's select, draw, commit sequence | none |
| 14 | Test fixtures: an empty `SensorSnapshot` in six test modules; whole `WsFrame` literals (with `StatusPayload` and `HealthPayload`) in two server test constructors, `query/projection.rs` `sample_ws_frame` and `transport/view_assembler.rs` `sample_snapshot` (the 67-line clone; corrected by round 2 F2) | in-feature (snapshot); row (frames) | Test-only, but each new self input edited every `SensorSnapshot` copy (`85d4232f0`, `abebb1754`, `58af357d5`, `42d26d43e`) and each new health field every frame literal | T27.F04 (snapshot); T30.F24 (frames) |

Observation outside the triage: `DriveCensus` counts drive edges by
`own_weight()` while `RingRuleCensus` reads the composed `edge_weight()`;
whether a bundle member's census should read its applied weight was not
checked.

## Review

- **Job.** One fresh read-only `codex exec` job through
  `scripts/codex-review track-design`, all six checks, coverage and Intent,
  over `docs/roadmaps/t30-core-boundaries.md`, `docs/roadmap.md` and
  `docs/architecture.md`, with an intent export of the DRY-review session
  (user and assistant turns 1–7 and the decisions they recorded, without
  tool output). Report kept outside the repository.

## Coverage

| Check | Verdict | What was examined | Findings or why clear |
| --- | --- | --- | --- |
| C1 Code decomposition | clear | F21's operand and effect declaration and its consumers; F22's birth operation; lab aggregation helpers | Genome facts and birth rules keep distinct owners |
| C2 Task decomposition | finding | Both rows, the master order, T27/T31/T32 dependencies, the concurrent-start rule | F1 |
| C3 Domain boundaries | clear | Architecture §§1–4, `creature/birth.rs`, mutation APIs, server wire conversion | No ownership boundary changes; G31 has a payer |
| C4 Premises | finding | The recorded debt-first decision, duplicate classifications, birth clamp, the behavior-preserving contract, the lab sites | F1; factual corrections I1, I2 |
| C5 Larger design flaw | finding | `6c993d448`, `5545eb64e`, `038441a5d`, `0d497ec38`, `52fe27e78`, `8f9c115c9`, `9e793b135` | F21 is structural; step-back SB1 on the runtime execution context |
| C6 Workarounds | finding | Opcode matches, lab mutation copies, both engine entry points, birth readers, kept sampler/interpreter/wire matches | F2 |

## Findings and dispositions

| ID | Severity | Finding | Disposition |
| --- | --- | --- | --- |
| SB1 | step-back | Runtime execution context: the mode and backend wrappers thread the same memory, energy, sensor, config and output arguments; `8f9c115c9` changed memory types across all of them and `9e793b135` added another long interface. The triage's "tradeoff" verdict does not settle it | Upheld; the user chose "Add T30.F23" (round 2) |
| F1 | P1 | G31's proposed exception (no open mechanism adds a VM opcode) contradicts the recorded requirement that every architecture debt is paid first, enforced by dependencies because priority alone fails under concurrent starts | Upheld as a premise conflict; the exception was withdrawn and the user chose "Add F21 and F22 to the roots" (round 2) |
| F2 | P2 | `neighborhood/births.rs` `per_birth_result` promises production births and mutates through `apply_mutations_on_units` without the birth clamp, a fourth copy with no payer | Fixed: F22's note and goal cover the birth reader and both engine entry points, keeping the drift walk's and one-event screens' supply policies |
| D1 | Draws | Preserving field order is not enough: per-opcode selection draws (`JumpIfZero`'s `gen_bool`) must stay byte-equal | Fixed in F21's note |
| I1 | Fact | `campaign.rs:1304` is in `#[cfg(test)]`, so the lab has two live breeding sites, not three | Fixed in F22's note and the triage table |
| I2 | Fact | The lab's aggregation is `Events::add`, not `MutationTotals::add` | Fixed in F22's note and the triage table |
| I3 | Intent | Grouping, ids, G31, placement and the deferral of small items were planner proposals | Labelled as proposals; the user answered four of them in turn 9 (round 2); ids, G31 and placement remain proposals |

## Intent

| Source quote | Owning requirement |
| --- | --- |
| Turn 7: "Anything we find in this session that should be a refactor should be handed off to a subagent for triage/adding to the roadmap." | This triage; T30.F21 (G31), T30.F22, T30.F23, T30.F24 and the T27.F04 in-feature step |
| Turn 7: "follow your recommendations and implement both" | The clone ratchet and the lens3 search rule, a separate change outside these rows |
| Turns 1–5 and turn 7's two trial requests (semantic mode, similarity-rs overlap) | No owning row: their output is this triage's input |
| Master record: "all architecture debt is paid first" (user, 2026-10-27) | Unchanged; F21 and F22 join the remaining mechanisms' roots |
| Turn 9: "Add F21 and F22 to the roots" | `Depends on` of T27.F04, T31.F02, T31.F03, T32.F01, T32.F03; T30 and master notes |
| Turn 11: "Make F23/F24 roots" | The same five `Depends on` lists also name T30.F23 and T30.F24, as a scheduling choice (round 3) |
| Turn 13: "Add a census row" | T30.F25 row and note; placement after T30.F24 and not a root are assistant proposals (round 4) |
| Turn 9: "Add T30.F23 (Recommended)" | T30.F23 row and note |
| Turn 9: "One sweep row (Recommended)" | T30.F24 row and note; the round-1 deferral category is retired |
| Turn 9: "Yes, declare it (Recommended)" | T27.F04's note in T27's Notes for AI Agents; the snapshot fixture is out of F24 |

Could not verify: the raw tool reports (kept outside the repository); the
source conversations of the inherited debt-first, behavior-preservation and
clamp requirements, which the repository records support; runtime
equivalence, pins and gates, which are the rows' own verification.

## Round 2

After the user's answers (export turns 8–9: "Add F21 and F22 to the roots",
"Add T30.F23 (Recommended)", "One sweep row (Recommended)", "Yes, declare
it (Recommended)"), F23 and F24 were drafted, F21 and F22 added to the
`Depends on` of T27.F04, T31.F02, T31.F03, T32.F01 and T32.F03, and
T27.F04's note given the snapshot constructor. A second fresh job of the
same kind reviewed `docs/roadmaps/t30-core-boundaries.md`,
`t27-social-signals-and-exchange.md`, `t31-reward-learning.md`,
`t32-brain-composition.md`, `docs/roadmap.md` and `docs/architecture.md`
with the extended export. Coverage: C1, C3 and C5 clear; C2, C4 and C6
findings (F1, F2). No `step-back:` finding. It judged the opcode
duplication, the `WriteSignal` miss, the two live lab sites and the
test-only third call, the missing clamps, the dispatch plumbing and the six
snapshot constructors supported, and the F21/F23 and F21/F24 file overlaps
correctly left to integration.

| ID | Severity | Finding | Disposition |
| --- | --- | --- | --- |
| F1 | P2 | F23's five prerequisite edges rest on an unsupported premise: T31.F02's expectation sits beside learned traces and is applied after cognition, T32.F03's clock marker lives in `GraphRuntimeState`, which F23 keeps outside the context; the user's root answer named F21 and F22 only | Adopted: F23's edges removed from all five roots; F23 keeps its priority position. The assistant decision the coordinator asked for is now "not a root", recorded with its reason in T30's notes |
| F2 | P3 | F24's fixture inventory counted `state.rs`'s production `build_ws_frame` as a test literal; the duplicates are two test constructors | Fixed in F24's note and the triage table |
| C1 | Claim | "Each new input edited all of these signatures" overstates the history: `9e793b135` changed the Graph interfaces only | Fixed: F23's note says several signatures, naming what each commit changed |

Could not verify (round 2): the raw tool reports; the source
conversations of inherited requirements (debt-first rule, preservation
contract, T29.F02's clamp, T27.F04, T31 and T32 choices), which repository
records support; equivalence, draws, pins and performance, which are the
rows' own verification.

## Round 3

Round 2's F1 was adopted by removing F23's edges, and the user was asked
whether to commit the rows as drafted. The user answered (export turns
10–11): "Make F23/F24 roots". T27.F04, T31.F02, T31.F03, T32.F01 and
T32.F03 now depend on T30.F23 and T30.F24 as well. The notes record this as
a scheduling choice, not a technical prerequisite: round 2's F1 finding,
that no remaining mechanism needs F23's context, still stands. A third
fresh job of the same kind reviewed the changed files with the extended
export.
Coverage: C2, C3 and C5 clear; C1, C4 and C6 findings (F1, F2). No P1 and
no `step-back:` finding. It judged the F21/F22 and F23/F24 edges to match
export turns 9 and 11, and the notes' scheduling-not-prerequisite wording
correct.

| ID | Severity | Finding | Disposition |
| --- | --- | --- | --- |
| F1 | P2 | The observation outside the triage is a real defect with no payer: `neighborhood/drives.rs` counts and signs drive edges by `own_weight()`, which for a bundle member is only the modifier (`compose` is `scale * pattern + own`), so a member with zero own weight and a nonzero bundle term is missed and a sign can be wrong; the genome's `edge_weight` resolves it. Proposed a narrow census-correction row with its reading change declared | Confirmed in code; the user chose "Add a census row": T30.F25 |
| F2 | P3 | F23's note names three `MeshExecutionMode` implementations; `ReadRecording` (`neighborhood/input_use/reads.rs`) is a fourth that repeats the dispatch arguments and calls both backends | Fixed in F23's note |

Could not verify (round 3): as round 2.

## Round 4

After round 3 the user was asked whether the drive-census defect (round 3
F1) should get its own row and answered (export turns 12–13): "Add a census
row". T30.F25 was drafted with its note, placed after T30.F24 in the master
order, and left out of the mechanisms' roots (assistant proposals). F23's
mode inventory was corrected (round 3 F2). A fourth fresh job of the same
kind reviewed the changed files with the extended export.

Coverage: all six checks clear. No findings, no `step-back:` finding. It
judged the F21–F24 edges on all five roots to match export turns 9 and 11,
F25 independent of them, the drive-census defect and its fan-out exclusion
supported by code, and F22's and F25's reading exceptions narrow and
attributable. F25's placement and its absence from the roots remain
assistant proposals.

Could not verify (round 4): as round 2, plus the concrete extraction APIs
and migration inventories the rows leave to feature planning.
