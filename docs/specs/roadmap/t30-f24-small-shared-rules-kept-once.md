# T30.F24 — Small Shared Rules Kept Once

**Status**: Complete
**Last updated**: 2026-11-05
**Feature**: T30.F24
**Track**: [T30 — Core Boundaries](../../roadmaps/t30-core-boundaries.md)

## Goal

Creatures sense, mutate and are painted, observed and traced exactly as
before, and each of ten small rules that is copied today is written once,
beside the owner of the concept it interprets: the VM operators' node lookup,
the cohort setup the two mutation readers share, a visible other creature, a
cell inside a pattern's bounds, a pattern's point tail, the paint guard and
apply step with its one response type, the food-plane layout, the run
identity, and the server's test frame. A new rule of any of these kinds is
then one edit.

## Non-Goals

- No simulation, sampling, reader, wire or telemetry change: no draw, pin,
  reading version, JSON field, attribute or output order changes.
- No change to `mutate_one_instruction_field` or any other per-opcode match
  (T30.F21, G31), to the dispatch arguments (T30.F23) or to the drive census
  (T30.F25).
- No change to production's `build_ws_frame` (`state.rs`), to the empty
  `SensorSnapshot` test fixtures (T27.F04's in-feature step), or to the CLI's
  `cohort_block`s (`v3-cli/src/bench/input_use.rs`, `mutation_effects.rs`),
  which project different readings.
- No change to the patterns' algorithms, parameters or draws, to `maze.rs`'s
  own grid walk, or to the fBm branch in `patterns/mod.rs`, which never leaves
  its bounds. The point tail keeps its hash order (A11, deferred).

## Inputs and Invariants

Inputs: the T30.F24 row and its Notes entry (user, 2026-11-04, "One sweep
row"), the [triage](../../progress/readings/t30-f21-f22-design-review.md)
items 3b, 6, 9, 13a–13d and 14 (frames), the Graph operators' accessor
`graph_node_mut` (`mutation/graph/operators.rs:30`) as the in-repo pattern
for A1, `scripts/clone-check` and its baseline, on `5351992d8`. The
preparatory audit A1–A11, with the jscpd clone pairs at its sites, is in the
[readings](../../progress/readings/t30-f24.md). The row depends on nothing.

| # | Invariant |
| --- | --- |
| 1 | **One VM node lookup (A1).** One accessor beside the VM operators returns the target node's `VmBackendDef` and its declarations through one split borrow (`NodeMut::into_backend_edit`), or `Err(NoApplicableTarget)` for a missing or non-VM node, as `graph_node_mut` does for Graph nodes. All 15 `apply_*` operators in `mutation/vm/operators.rs` take their VM def through it (the two read motifs through one helper on it that also returns their declaration count, capped at 255, or `NoApplicableTarget` when the node has none), with no `node_mut(..).expect(..)`, no `if let BackendDef::Vm` guard and no second borrow for `register_count`, `constants.len()` or `input_refs().len()`. Every draw happens in today's order; `applicable_indices` stays the one selector of VM nodes, so the non-VM result (today `Ok(())` with no edit) is on a path no caller reaches. |
| 2 | **One cohort setup (A2).** `neighborhood/mutation_effects` owns one setup that builds the one-event `MutationConfig`, the recorded contexts and their `extinct: no living creature at the terminal tick` error, the `Extension` and the founder cohort, and runs a caller's per-cohort reading over founder, drift and selected (the selected error mapped as today). Both `observe` functions use it; neither keeps its own copy. |
| 3 | **One visible other creature (A3).** One iterator in `sensors/reducers.rs` yields each visible cell with its occupant, skipping the own cell and the observer, in `visible` order. `reduce_occupancy` and `rank_nearby_creatures` both read it; the ranking sort and its tie-break order are unchanged. |
| 4 | **One bounds rule (A4).** `PatternBounds::cell(x: i32, y: i32) -> Option<(u16, u16)>` in `config/terrain.rs`, beside `clipped_to`, is the one "cell inside the bounds" test: it returns the cell when it lies inside the bounds and is a `u16` cell, narrowing by `try_from`, so a far edge past `u16::MAX` drops the cells beyond it instead of wrapping them to the near edge. `noise` calls it, and `lines`, `spiral` and `star` reach it through one cell insert in `patterns/mod.rs` that floors a point and adds the returned cell; none spells the comparison or narrows with `as`. For bounds whose far edge fits in `u16` (the only bounds today's endpoint sum handles without overflow) the result equals today's test. No caller passes other bounds: seeding and the server's pattern handlers clip them to the world (`clipped_to`), so the far edge is at most the world's width or height; for a direct caller, where today's sum panics in debug builds and wraps in release, the rule returns the representable cells. |
| 5 | **One point tail (A5).** One function in `patterns/mod.rs` turns a generator's cell set into `Vec<PaintPoint>` as the five tails do today, in the set's iteration order; `lines`, `maze`, `noise`, `spiral` and `star` end in it. It carries the `WORKAROUND(T30.F26)` marker for A11: the points should leave in one fixed order. |
| 6 | **One paint guard and apply step (A6).** `http/paint.rs` owns the lock with the not-`Running` guard (today's `InvalidStateTransition`, `expected: "idle or paused"`, `current: "running"`) and one step that applies points, computes `world_static_changed`, publishes the frame with its dirty rect and builds the response, including the empty-points response. `paint` and `pattern::apply` keep their own validation, point source and dirty rect, and use both. Lock order and what is held across the publish are unchanged. |
| 7 | **One paint response (A7).** Both handlers return `PaintResponse`; `ApplyResponse` is deleted with its generated `ApplyResponse.ts`, `wire_types.rs` renders one type, and `frontend/src/api/rest.ts` `patternApply` returns `PaintResponse`. Both responses' JSON is byte-identical to today's. |
| 8 | **One food-plane layout (A8).** The density planes are a type in `query/cache.rs` that owns the plane-major layout: built from the frame as `build_food_density_planes` builds them, and walked over a rect, yielding `(x, y, type_idx, density)` for density > 0 in type, then row, then column order. `assemble_detail_payload` and `assemble_overview_payload` iterate that walk and compute no plane index themselves; the detail food order and the overview's per-bucket f32 sums are unchanged. |
| 9 | **One run identity (A9).** `RunHandle` (`v3-telemetry/src/lib.rs`), which owns run identity, yields the identity attributes once (`petri.run_id`, `petri.seed`, `petri.world`, `petri.recipe` when given, `petri.config_digest` for the digest a writer stamps). `trace.rs` `identity`, `windows.rs` `identity` and `lib.rs` `emit_with` emit from it, each in its own value type; every span's and record's attribute keys, values, types and order are unchanged. |
| 10 | **One test frame (A10).** One `#[cfg(test)]` constructor beside `WsFrame` in `state.rs` builds a paused frame at tick 12 over a given `FramePayload`, its status and health zeroed except `mean_energy` 5.0, which both literals set, and the population, the frame's creature count (the one value they set differently, 1 and 2); `query/projection.rs` and `transport/view_assembler.rs` tests use it and hold no `StatusPayload` or `HealthPayload` literal. |
| 11 | **No behavior change.** Every `deterministic` block, census pin, `mutation-effects` and `input-use` reading, proptest assertion, wire payload and telemetry attribute is identical to `5351992d8`'s, and every output order is today's; a moved pin is a defect, never a re-pin. |
| 12 | **Clones gone.** jscpd at `scripts/clone-check`'s settings, run over the touched files, reports none of the clone pairs the readings list for A1, A2, A4–A6 and A8–A10; `scripts/clone-check` passes with its baseline rewritten after the refactor. |

## Architecture

Against [`docs/architecture.md`](../../architecture.md) rule 1 (one owner per
concept), each rule moves to its concept's owner and the copies read it:
`mutation` reads the genome's node handle once per operator (genome owns
nodes, T30.F17); readers' cohort setup lives in `mutation_effects`, which
already owns `Cohort`, `CohortParent`, `WorldInputs` and the contexts that
`input_use` imports; perception's visible-occupant rule stays in `sensors`;
the bounds rule joins `PatternBounds` in `config` (the layer below
`patterns`, which owns pattern parameters), and the point tail stays in
`patterns`; the paint guard, apply step and response type stay in
`v3-server`'s `http` and its wire types; the plane layout stays in
`v3-server`'s `query` cache that writes it, read by `transport`; run identity
stays in `v3-telemetry`'s `RunHandle`, its stated owner (section 2). No
dependency edge is added, no section 5 debt is paid or added, and no boundary
moves, so `docs/architecture.md` is not edited. T30.F21 owns
`mutate_one_instruction_field` in the same file as A1; the two edits do not
overlap.

## Telemetry

Not applicable: no signal, attribute, configuration value or setting is added
or changed; invariant 9 keeps every span's and record's attributes as they are.

## Verification Plan

**Question.** F24 claims no trajectory, draw, reading, payload or attribute
changes; a gate `deterministic` block that differs from the parent's, or a
severe gate tick-time regression on the sensor or mutation paths it rewrites,
shows it wrong.

| Check | Declared | Reason |
| --- | --- | --- |
| Benchmark profiles | `gate` | It rewrites tick-loop code (sensor reducers, VM mutation operators) where no population reading is in question, so the gate's byte-equal blocks and tick time answer it. |
| Slow tests (`make rust-test-slow`) | `not run` | It touches no `crates/v3-lab` file. |

## Implementation Tasks

- [x] A1: the VM node accessor and the 15 operators through it (invariant 1).
- [x] A2: the shared cohort setup in `mutation_effects`; both `observe`s use it (invariant 2).
- [x] A3: the visible-other-creature iterator; both reducers use it (invariant 3).
- [x] A4–A5: `PatternBounds::cell` and the shared point tail; the five generators use them (invariants 4–5).
- [x] A12: the `WORKAROUND(T30.F26)` comment at `generate_pattern`'s entry: the bounds should be clipped into `u16` space once there, as the fBm branch clips its own.
- [x] A6–A7: the paint guard and apply step, one `PaintResponse`, regenerated types and `rest.ts` (invariants 6–7).
- [x] A8: the food-plane type and its rect walk; both payloads use it (invariant 8).
- [x] A9: run identity from `RunHandle` for spans and records (invariant 9).
- [x] A10: the `WsFrame` test constructor; both test modules use it (invariant 10).
- [x] Tests for what is new: the accessor's non-VM result, the bounds rule's edges, and the detail payload's food order and an overview bucket's summed density over more than one cell, pinned on today's code before A8 (invariant 8); existing tests pass unchanged in what they assert (invariant 11).
- [x] A11: the `WORKAROUND(T30.F26)` comment at the point tail (invariant 5).
- [x] `scripts/clone-check --update-baseline` after the refactor, for a commit of its own (invariant 12).

## Verification

- [x] Focused tests: `cargo test -p v3-core`, `-p v3-server`, `-p v3-telemetry`, including the A8 order pins in `transport/view_assembler.rs` and the A4 `u16`-edge regression (`patterns::tests::bounds_past_the_last_cell_emit_no_wrapped_points`, property `traced_patterns_stay_inside_bounds`, both failing before `PatternBounds::cell`) -> pass; counts in the [readings](../../progress/readings/t30-f24.md) `## Verification`.
- [x] Build and lint: `cargo check --workspace --all-targets`, `cargo fmt --all --check`, `make rust-clippy` -> pass, no warning; readings.
- [x] Frontend (A7 wire type): `biome check src/`, `tsc --noEmit -p .`, `vitest run` -> pass; readings.
- [x] Clones: jscpd over the touched files -> none of the readings' listed pairs; `scripts/clone-check` -> pass on the rewritten baseline; both in the readings.
- [x] Self-review: `simplify` over `5351992d8..HEAD` -> two fixes (`HealthPayload` derives `Default` under `cfg(test)`; `FoodDensityPlanes::from_frame` has one skip condition); reruns in the readings.
- [x] `make check` at the tested commit `146f6a318` (rebased onto `main` after T30.F25 and T30.F23 closed) -> exit 0; the gate's code at `ea78bf70a` differs from it only by the comment re-key to `WORKAROUND(T30.F26)` and documents; readings `## Close`.
- [x] Gate: summary at `docs/progress/features/t30-f24.json`, `deterministic` blocks equal to the parent's, local raw hash/byte count and verification time checked, series entry points to the summary, no full report staged.

## Performance and Goal Impact

**Predeclaration — written before the run.** Not a mechanism feature; no
natural analog applies. The gate is compared with the epoch baseline under the
workflow's thresholds. Every `deterministic` block is expected byte-equal to
the parent's. No compute cost is predeclared: the reducer iterator and the VM
accessor compile to today's loops, so the tick time is expected unchanged
within noise. No indicator is expected to move; any moved indicator is a defect. The epoch is not re-pinned.

**Measured verdict.** Gate passed, as predeclared. Command `make bench PROFILE=gate FEATURE=t30-f24` at `ea78bf70a`; CLI exit 0 (`measurement_evidence.cli_exit`), outer `make` exit 0 (observed in the command log); `severe` false against `t27-f02.json` and `t33-f01.json`, every counter at 0.000000 % delta, `deterministic` block equal to both. Raw `.bench-artifacts/t30-f24/gate.json` (local, 195,378 bytes, sha256 `f99c7695d8a2603674697a4542f4469f706af33a281f8b273182500f5b87a051`, `verified_local`); summary 49,535 bytes. No wall-clock comparison entry, so no tick-time flag. No indicator moved; epoch not re-pinned.

- Summaries of the declared profiles: [gate](../../progress/features/t30-f24.json).
- Full readings: [`docs/progress/readings/t30-f24.md`](../../progress/readings/t30-f24.md).

## Success Criteria

- [x] Each of the ten rules (A1–A10) is written once at its owner, and no copy remains at the sites the audit lists.
- [x] Every pin, reading, draw, payload and attribute is unchanged, and the gate's `deterministic` blocks equal the parent's.

## Notes for AI Agents

- Decision: the spec owner runs as Opus 5.5 at effort high in place of the Fable definition (user usage override, 2026-11-05).
- Decision: rows A1–A10 of the preparatory audit (readings) are in-feature; A7's single response type and A9's record writer go beyond the row's list because each is a further copy of a rule the row names.
- Deferred: the point tail in `patterns/mod.rs` (A11, `WORKAROUND(T30.F26)`): points leave in a `std` `HashSet`'s per-instance order, which orders the evicted creatures' removals when the server applies a pattern (`Simulation::apply_paint`), so that apply is not reproducible; fixing the order changes behavior the row keeps; paid by T30.F26.
- Deferred: review P2 (lens 1), the A11 hash order of `into_paint_points` still reaches `Simulation::remove_creature`'s slot reuse; paid by T30.F26.
- Deferred: review P2 (lens 1), the spec-owner override bullet cites a user decision with no record in the repo; the override was given in the 2026-11-05 goal command.
- Deferred: `patterns/mod.rs` `generate_pattern` (A12, `WORKAROUND(T30.F26)`): `noise`'s uniform and fill draws, `star::distribute_centers` and `maze` still add `u16` coordinates that overflow for bounds whose far edge passes `u16::MAX` (a debug panic, a release wrap); no caller passes such bounds, and clipping them once at entry changes those draws; paid by T30.F26.
- Cost: `/usage` totals not collected (a user command); implementer passes 5 (build, self-review, P1 remediation, A12 marker, marker re-key) with advisor consults 2, 2, 1, 0, 1; spec-owner resumes after Plan 5; Codex challenge rounds 2, final verdict `ready`; final review P1 1 / P2 2 (lens 1), none (lens 2), none (lens 3).
