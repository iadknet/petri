# T30.F26 — Patterns Draw in a Fixed Order inside u16 Bounds

**Status**: Complete
**Last updated**: 2026-11-05
**Feature**: T30.F26
**Track**: [T30 — Core Boundaries](../../roadmaps/t30-core-boundaries.md)

## Goal

A pattern applied to a paused live world places its barriers and removes the
creatures it covers in the same order every time it is applied with the same
seed, and a pattern whose bounds reach past the last addressable cell draws
inside them instead of overflowing, with every seeded world's terrain, draws
and benchmark pins unchanged.

## Non-Goals

- No change to a generator's algorithm, parameters or draws for bounds whose
  exclusive far edges are at most 65,535 on both axes, which is every bounds a
  caller passes today.
- No change to `PatternBounds::cell`, to the world clip seeding and the
  server apply (`clipped_to`), to the server's request validation, to
  `expand_brush` or to `Simulation::apply_paint`.
- The generators keep their `HashSet` cell sets: membership is all they use,
  and the order is fixed once at the point tail.

## Inputs and Invariants

Inputs: the T30.F26 row and its Notes entry (user, 2026-11-05, "Add one T30
row (Recommended)", accepting "a sorted point tail plus a u16 clip at
generate_pattern's entry"; and "Qualify the Goal (Recommended)" for the
track's exception), the row's [design review](../../progress/readings/t30-f26-design-review.md),
T30.F24's accepts A11 and A12 ([readings](../../progress/readings/t30-f24.md))
and its invariants 4 (one bounds rule, `PatternBounds::cell`) and 5 (one
point tail), on `821ed6622`. The preparatory audit P1–P6 is in the
[readings](../../progress/readings/t30-f26.md). The row depends on T30.F24,
which is checked.

| # | Invariant |
| --- | --- |
| 1 | **One fixed order (P1).** `generate_pattern` returns, for every pattern type, points strictly ascending in `(y, x)`, one per cell. The point tail `into_paint_points` sorts the generator's cells into that order; the fBm branch, which pushes rows in order, already returns it. The same bounds, parameters and seed return an identical `Vec`, so the server's pattern apply hands `Simulation::apply_paint` the same point order, and it evicts and removes the covered creatures in the same order, every time. |
| 2 | **One clip into cell space (P2–P4).** `generate_pattern` clips its bounds once at entry so that the origin is kept and each extent is cut to at most 65,536 minus the origin (an exclusive end of at most 65,536, so cell 65,535 stays addressable). The clip is an operation on `PatternBounds` that shares one extent rule with `clipped_to`, not a third formula. Every generator, the fBm branch among them, reads only the clipped bounds; the fBm branch's own clip is deleted. No generator adds a `u16` coordinate whose sum can pass 65,535: maze's south and east edges are the origin plus (the extent minus one). |
| 3 | **Caller bounds unchanged.** For bounds whose exclusive far edges are at most 65,535 on both axes the clip is the identity and no generator's sum overflows today, so every generator's draws and point set equal `821ed6622`'s; only the order of the points changes. Seeding and the server pass only such bounds, because both clip to a world whose extents are `u16`. Bounds ending exactly at 65,536 are also left whole by the clip, but today's maze overflows on them (`add_edge_openings`), so they fall under invariant 4. |
| 4 | **Bounds past the edge draw inside them.** For any bounds and seed, every generator returns without panicking in debug or release builds, and every point lies inside both the input bounds and `u16` cell space. What it returns there is the clipped bounds' pattern; T30.F24's `bounds_past_the_last_cell_emit_no_wrapped_points` keeps passing. |
| 5 | **No pin moves.** Seeded terrain (`set_barrier` is order-free), the preview's bitmap and `cell_count`, the pattern apply's paint statistics, every `deterministic` block, census pin, proptest assertion and wire schema equal `821ed6622`'s. What changes is the server pattern apply's removal order, which becomes reproducible, with the order-dependent totals it feeds (the removal-loss sum and the mutation-outcome classification that reach the published health payload), and the output for bounds no caller passes (invariant 4): the exception the track's preservation criterion records. |
| 6 | **Tests assert the order (P5, P6).** One determinism test over the six pattern types compares the returned `Vec`s, replacing the six `HashSet` comparisons; it fails on `821ed6622`. The `u16`-edge property covers all six pattern types and asserts invariants 1 and 4. A property on `PatternBounds` pins the cell-space clip (origin kept, extent `min(extent, 65,536 - origin)`). Both markers `WORKAROUND(T30.F26)` are gone. |

## Architecture

Against [`docs/architecture.md`](../../architecture.md) rule 1, both rules
stay with their owners. The bounds clip belongs to `PatternBounds` in
`config` (`config/terrain.rs`), which already owns the world clip
`clipped_to` (applied by `simulation/seeding.rs` and
`v3-server/src/http/pattern.rs` `validate_request`) and the cell test `cell`
(applied by `noise` and the shared cell insert in `patterns/mod.rs`); the
cell-space clip joins them on one extent rule and replaces the fBm branch's
private formula, so `patterns` interprets no bounds arithmetic of its own.
The point order belongs to `patterns`' one point tail; its readers are
`kernel/paint.rs` `expand_brush`, which keeps first-seen order, and through
it `Simulation::apply_paint`'s removal order (`simulation`); seeding and the
server's `encode_bitmap` read the points order-free. The feature pays
T30.F24's two accepts, adds no dependency edge (`patterns` already imports
`config`), pays or adds no section 5 debt and moves no boundary, so
`docs/architecture.md` is not edited.

## Telemetry

Not applicable: no signal, attribute or setting is added or changed, and the
paint statistics a pattern apply reports keep their counts.

## Verification Plan

**Question.** F26 claims seeded terrain, draws and every pin stay byte-equal
while the point tail is sorted and the bounds are clipped at entry; a moved
recipe map digest in `baseline_worlds::recipe_seed_time_maps_are_pinned`
(each goal recipe's seeded terrain) or a gate `deterministic` block that
differs from the parent's shows it wrong.

| Check | Declared | Reason |
| --- | --- | --- |
| Benchmark profiles | `gate` | The track's Verification note declares it: no population reading is in question, and the gate's byte-equal blocks confirm the tick loop it runs is untouched; its default config seeds no terrain layer, so terrain preservation is shown by the recipe map pins, which the focused tests run. |
| Slow tests (`make rust-test-slow`) | `not run` | It touches no `crates/v3-lab` file. |

## Implementation Tasks

- [x] Tests first, red on `821ed6622`: `same_seed_returns_identical_points` (the `Vec` determinism test over the six pattern types) and the six-type `traced_patterns_stay_inside_bounds` (invariant 6), in `patterns/mod.rs`.
- [x] P4: `PatternBounds::clipped_to_cells` beside `clipped_to`, both calling one private extent rule `clipped_to_ends`, with the property `clipped_to_cells_ends_inside_cell_space` (invariants 2 and 6).
- [x] P2, P3: `generate_pattern` clips once at entry; the fBm branch's clip is deleted; maze's far edges are origin plus (extent minus one); the marker at `generate_pattern` is gone (invariants 2–4).
- [x] P1: `into_paint_points` returns ascending `(y, x)`; its marker is gone (invariant 1).
- [x] P5, P6: the six set-based determinism tests are replaced; `traced_patterns_stay_inside_bounds` covers all six types, asserts strict `(y, x)` order, and its overflow comment is gone (invariant 6).

## Verification

Code at `887d1f0ad`.

- [x] Focused tests: `cargo test -p v3-core --lib patterns` -> 42 passed; `cargo test -p v3-core --test terrain --test baseline_worlds` -> 20 passed, 1 ignored, and 10 passed (`recipe_seed_time_maps_are_pinned` ok); `cargo test -p v3-core --lib config::terrain` -> 4 passed; `cargo test -p v3-server pattern` -> 5 and 4 passed. Red runs on `821ed6622` are in the readings.
- [x] Markers: `grep -rn 'WORKAROUND(T30.F26)' crates` -> no match.
- [x] Build: `cargo check --workspace --all-targets`, `cargo fmt --all --check`, `make rust-clippy` -> clean.
- [x] Gate: `make bench PROFILE=gate FEATURE=t30-f26` -> CLI exit 0, outer exit 0, `severe` false against `t27-f02` and `t30-f22`, no counter flagged; `deterministic` block equals `t30-f25`, `t30-f22`, `t27-f02` and `t33-f03` (the parent has no gate summary of its own); summary `docs/progress/features/t30-f26.json` (49,541 bytes), raw 195,376 bytes sha256 `e831ee35916e4b98` verified local, series entry added, no full report staged.

## Performance and Goal Impact

**Predeclaration — written before the run.** Not a mechanism feature; no
natural analog applies. The gate is compared with the epoch baseline
(`t27-f02.json`) and the parent's gate summary under the workflow's
thresholds. Every `deterministic` block is expected byte-equal to the
parent's. No compute cost is predeclared: the sort runs once per terrain
layer at seeding and once per server apply, outside the tick loop, and the
clip is a few comparisons per call, so the tick time is expected unchanged
within noise. No indicator is expected to move; any moved indicator is a
defect. The epoch is not re-pinned.

**Measured verdict.** Gate ran at `ccb235cfc` (code `887d1f0ad`): `severe` false, no threshold flagged, all nine per-creature-tick counters delta 0.000000% against `t27-f02` and `t30-f22`, and the `deterministic` block equals the previous closures'. As predicted, no indicator moved and the epoch is not re-pinned; terrain preservation rests on the recipe map pins in the focused tests. Readings: [`t30-f26.md`](../../progress/readings/t30-f26.md).

- Summaries of the declared profiles: [gate](../../progress/features/t30-f26.json).
- Full readings: [`docs/progress/readings/t30-f26.md`](../../progress/readings/t30-f26.md).

## Success Criteria

- [x] A pattern returns its points in one fixed order, so the same pattern applied with the same seed removes the creatures it covers in the same order.
- [x] A pattern whose bounds pass the last `u16` cell draws inside them without overflowing, through one clip at `generate_pattern`'s entry.
- [x] Seeded terrain, draws and every pin are unchanged, and the gate's `deterministic` blocks equal the parent's.

## Notes for AI Agents

- Decision: audit rows P1–P6 (readings) are in-feature; P4–P6 go beyond the row's two mechanisms because each is a copy of, or a test hiding, the rule the row fixes.
- Decision: final review found no P1 (lens1 one P2, lens2 none, lens3 one P3); lens1's P2 on the track Notes gate reason was a factual error and is corrected in the track roadmap.
- Deferred: lens3 P3, `patterns/mod.rs` test helper `all_patterns` lists the six `PatternParams` variants by hand with no exhaustiveness guard; advisory, no row.
- Cost: /usage totals not collected (user not asked mid-run); implementer 2 passes (advisor consults 2, 1); spec-owner resumes after Plan 0; Codex challenge 2 rounds, final verdict ready; reviewers lens1 1 P2, lens2 0, lens3 1 P3; the first lens attempt hit the Codex usage limit and was rerun.
