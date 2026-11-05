# T30.F22 — The Lab Breeds as Births Do

**Status**: Complete
**Last updated**: 2026-11-05
**Feature**: T30.F22
**Track**: [T30 — Core Boundaries](../../roadmaps/t30-core-boundaries.md)

## Goal

Offspring bred by the lab and by the birth reader mutate through the same
step a production birth runs, and that step belongs to the birth constructor:
mutation of the parent's genome under the config's body ranges and sensor
context, then the body clamp. `Zygote::conceive`, the lab's `breed` and
`mutants`, and the birth reader's own-units births call it, so a change to how
births mutate reaches those readings by construction. No simulation behavior
changes.

## Non-Goals

- No change to the mutation engine, its two entry points or any draw: the
  step calls `MutationEngine::apply_mutations_in` exactly as `conceive` does
  today.
- The drift walk's own births and checkpoint births (`walk_units`,
  `neighborhood/drift.rs`), the one-event screens (`mutation_effects`,
  `input_use`) and every engine-level test or fixture keep their own supply
  policy and their direct engine calls.
- No change to lab selection, scoring, summaries or their schema; no new lab
  knob.
- No other copy of `config.sensor_context(config.world.food.types.len())`
  outside the birth paths is consolidated.

## Inputs and Invariants

Source of truth: the T30.F22 row and its note in the
[T30 track](../../roadmaps/t30-core-boundaries.md), and the
[F21–F22 design review](../../progress/readings/t30-f21-f22-design-review.md)
(triage item 7, findings F2, I1, I2). No dependencies. The preparatory audit
is in the [readings](../../progress/readings/t30-f22.md#preparatory-refactor-audit).

Options considered for the step's shape (local evidence; no external
dependency fits an in-crate call): a free function over the parts (callers
still resolve ranges and sensor context by hand, which is the copying the row
names); a clamp added at each copy (a workaround that leaves the next added
step to be copied again); and a config-resolved value owned by the birth
constructor, chosen because the lab and `conceive` then pass only the config.

1. **One step.** `creature/birth.rs` exposes the mutation step as one
   operation on a value resolved from a `SimulationConfig`: the mutation
   config, `body_ranges(config)` and
   `config.sensor_context(config.world.food.types.len())`. Applying it takes
   the parent's genome, the parent's sorted reachable node indices, a
   `ParentExecuted` and the RNG; it clones the genome, calls
   `apply_mutations_in` with exactly today's arguments, clamps the child's
   body to the same ranges, and returns the child genome, the
   `MutationSummary` and the `InheritanceMapping`. Draw order and draw count
   are unchanged.
2. **One resolution.** The value has a public constructor from a
   `SimulationConfig` and one crate-private constructor from parts, called
   only by an `EvalContext` method that pairs a given `MutationConfig` (the
   readers receive it apart from the context) with the context's
   `body_ranges` and `sensors`. `EvalContext::from_config` takes those two
   from the config-resolved value instead of resolving them itself.
3. **Production birth.** `Zygote::conceive` calls the step with the parent's
   `reachable_nodes()` and its dispatch-record query; its payload capture,
   provenance and return value are unchanged.
4. **Lab.** `campaign.rs` `breed` and `readings.rs` `mutants` resolve the
   value once per call from the arm's config and call the step with the
   parent's `mesh_reachable_nodes` and the frozen record's query, as today.
   The lab test copies of the same rule (`campaign.rs:1304`,
   `tests/exploration_probe.rs:116,278,352`) call it too.
5. **Birth reader.** `per_birth_result` and `per_birth_reading` births (the
   subject's own units) go through the step built from the reader's
   `MutationConfig` and `EvalContext`. `per_birth_result_on_units` and
   `per_birth_reading_on_units` (the drift walk's checkpoint births on
   `walk_units`) keep the engine's units entry and no clamp. One per-birth
   loop serves both; public signatures are unchanged.
6. **Lab aggregation.** `summary.rs` `Events::add` merges its three keyed maps
   through `ladder.rs` `add_keyed`, made `pub(crate)`.
7. **No reading moves.** Every committed config, fixture and benchmark parent
   carries a body inside its config's ranges (founder bodies are built under
   the config, whose normalization keeps the founder capacity and share in
   range, and body edits apply under the ranges), so the clamp is idempotent
   on every path the tests, pins and gate exercise. A reading that moves is a
   defect unless it is traced to a parent body outside the ranges and
   recorded in the readings file.

Engine entry-point inventory (`apply_mutations_in`, `apply_mutations_on_units`):

| Site | Kind | After F22 |
| --- | --- | --- |
| `creature/birth.rs:175` `Zygote::conceive` | production birth | inside the step |
| `v3-lab/src/campaign.rs:895` `breed` | lab birth | calls the step |
| `v3-lab/src/readings.rs:751` `mutants` | lab birth | calls the step |
| `neighborhood/births.rs:321` own-units births | birth reader | calls the step |
| `neighborhood/births.rs:321` `walk_units` births | drift checkpoint supply | stays on the engine |
| `neighborhood/drift.rs:209` walk births | drift supply | stays |
| `neighborhood/mutation_effects/mod.rs:470` | one-event screen | stays |
| `v3-lab/src/campaign.rs:1304` (test) | `breed`'s expectation | calls the step |
| `neighborhood/births.rs:492` (test) | `per_birth_result`'s expectation | calls the step |
| `v3-lab/tests/exploration_probe.rs:116,278,352` (ignored probes) | lab-birth copies | call the step |
| `creature/birth_tests.rs:302` (parity test) | guards the copies | replaced (task 1) |
| `creature/birth_tests.rs:358,509`, `creature/state.rs:639`, `neighborhood/battery.rs:662`, `neighborhood/drift.rs` tests, `mutation/engine/*` tests, `neighborhood/mutation_effects/tests.rs`, `neighborhood/input_use/tests.rs`, `v3-core/tests/{viability,baseline_worlds,priority_bid_reachability}.rs`, `v3-lab/src/ladder/track/tests.rs:426` | engine fixtures and characterizations | stay |

## Architecture

Owners touched: the birth constructor (`creature`, "one birth constructor for
founders and children"), which gains the exposed mutation step; `mutation`
keeps sampling and the engine unchanged; the body rules (`creature/body.rs`
`body_ranges`) and the body chromosome's `BodyGenome::clamp` are reused, not
copied; the readers (`neighborhood/births.rs`, `neighborhood/mod.rs`) and
`v3-lab` call the owner's operation instead of re-assembling it. The shared
rule changed is "how a birth mutates": its owner is `Zygote::conceive`
(`creature/birth.rs:174-183`), and the paths that interpret it are
`campaign.rs:895`, `readings.rs:751` and `births.rs:321`, which after F22 call
the owner's step. Imports stay downward (`neighborhood` and `v3-lab` above
`creature`). No section 5 debt is paid: the copies are not listed there. The
plan edits `docs/architecture.md` section 4's Birth bullet to say the
mutation step is one operation that every route promising a production birth
calls.

## Telemetry

Not applicable: no signal, counter or configuration value is added, and every
run, reading and lab summary is unchanged (invariant 7).

## Verification Plan

**Question.** F22 claims births, lab offspring and the birth reader's
offspring mutate through one step with no behavior change; a gate
`deterministic` block or work counter that differs from the epoch, a moved
pin, a changed birth-reader reading or a changed lab test or slow-tier output
would show it wrong.

| Check | Declared | Reason |
| --- | --- | --- |
| Benchmark profiles | `gate` | Production conception is rebuilt on the reproduction path, and the gate's deterministic blocks and work counters are the cheapest reading of a draw-stream or cost change; no population reading is in question. |
| Slow tests (`make rust-test-slow`) | `run` | The change edits `crates/v3-lab` (`campaign.rs`, `readings.rs`, `summary.rs`, `ladder.rs`), whose end-to-end runs are in the slow tier. |

## Implementation Tasks

- [x] 1. Test first: the step returns a child whose body is clamped into the
      ranges when the parent's body lies outside them and no event applies;
      `an_instruments_mutated_genome_equals_conceptions_for_the_same_draws`
      is replaced by it (audit A2).
- [x] 2. Add the step and its config-resolved value to `creature/birth.rs`;
      `Zygote::conceive` calls it (invariants 1 and 3; audit A1).
- [x] 3. `EvalContext::from_config` reads the value's ranges and sensors; the
      crate-private parts constructor serves the reader (invariant 2; A4).
- [x] 4. Route the birth reader's own-units births through the step and keep
      the `walk_units` path on the engine, in one loop (invariant 5; A3);
      `births.rs:492`'s expectation calls the step.
- [x] 5. `breed`, `mutants`, `campaign.rs:1304` and the three exploration
      probes call the step, resolved once per call (invariant 4; A1, A5).
- [x] 6. `Events::add` calls `add_keyed` (invariant 6; A6).
- [x] 7. Doc comments that name the engine as the birth path
      (`neighborhood/births.rs` module doc, `MutationEngine::apply_mutations_in`'s
      "every production birth" sentence, `EvalContext.body_ranges`) name the
      step instead.

## Verification

- [x] Focused tests: `cargo test -p v3-core creature::birth` and
      `cargo test -p v3-core neighborhood::births` -> result in the readings.
- [x] `cargo test -p v3-core --test viability` (birth path) -> result in the
      readings.
- [x] `cargo test -p v3-lab` -> result in the readings.
- [x] `cargo check --workspace --all-targets`, `cargo fmt --all --check`,
      `make rust-clippy` and `make clone-check` -> results in the readings.
- [x] `make rust-test-slow` -> result in the readings.
- [x] No direct engine call remains at the sites the inventory marks "calls
      the step" (`rg` over those files) -> recorded in the readings.
- [x] Gate: summary stored at `docs/progress/features/t30-f22.json`, local raw
      hash/byte count and verification time checked, series entry points to
      the summary, and no new full report staged.
- [x] `make check` (exit 0 at tested commit `5b1980882`) -> recorded in the readings.

## Performance and Goal Impact

**Predeclaration — written before the run.** No mechanism is added. The step
performs the same engine call and clamp `conceive` performs today, plus one
`Copy` resolution of two small values per birth, so no compute change is
expected in either direction. The gate is compared against the current epoch
at the standard thresholds with no re-pin; every `deterministic` block and all
work counters are expected identical, a differing block is a defect, and a
compute regression past the threshold goes to the spec owner, not to
acceptance. No indicator can move; the goal profile is not run (Verification
Plan).

**Measured verdict.** Gate on the rebased final code (`f075198ae` on main
`57fc6762a`): CLI and outer exit 0, `severe=false`, no threshold exceeded.
Every work counter is 0.000000% against the epoch baseline `t27-f02` and the
prior-feature summary `t30-f21`, and the `deterministic` block and the nine
per-creature-tick counters equal `t33-f03` (the latest gate summary on main
before this feature). As predeclared: no compute change, no differing block.
Wall clock 0.002999 ms per creature-tick, -80.4% against `t30-f21`
(host-load noise; wall levels are not fatal). Raw 195,434 bytes, summary
49,591 bytes. Details: readings.

- Summaries of the declared profiles: [gate](../../progress/features/t30-f22.json).
- Full readings: [`docs/progress/readings/t30-f22.md`](../../progress/readings/t30-f22.md).

## Success Criteria

- [x] `conceive`, `breed`, `mutants` and the birth reader's own-units births
      mutate through the one birth-owned step (the call-site check), so a
      changed body bound reaches each of them through the clamp task 1 tests.
- [x] The drift walk and one-event screens keep their supply policies.
- [x] Gate deterministic blocks and work counters match the epoch; lab and
      slow-tier tests pass unchanged.

## Notes for AI Agents

- Decision: the Plan step ran on Opus 5.5 at effort high in place of the Fable spec owner (user usage override, 2026-11-05).
- Decision: in-feature preparatory refactors A1–A6 of the [audit](../../progress/readings/t30-f22.md#preparatory-refactor-audit) are part of this feature's scope (Implementation Tasks 1–6).
- Decision: the drift walk's checkpoint births (`per_birth_*_on_units` on `walk_units`) stay on the engine without the clamp, as the drift walk's own supply policy the row keeps.
- Deferred: final-review lens 1 P3 (the planning-model override has no record outside this spec) needs no change; the user gave the override in the 2026-11-05 goal, which the first `Decision:` records. Lenses 2 and 3 raised no findings.
- Cost: 2 implementer passes (advisor consults 2 and 1), 0 spec-owner resumes after Plan, 2 Codex challenge rounds (final `ready`), final review lens 1 one P3 and lenses 2–3 none; gate ran twice, the second after the rebase onto `57fc6762a`; `/usage` totals not collected.
