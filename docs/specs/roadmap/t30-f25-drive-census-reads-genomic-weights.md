# T30.F25 — The Drive Census Reads the Genome's Weights

**Status**: Complete
**Last updated**: 2026-11-05
**Feature**: T30.F25
**Track**: [T30 — Core Boundaries](../../roadmaps/t30-core-boundaries.md)

## Goal

The drive census counts and signs every edge into a kind's drive sink by the
weight the genome composes for it, so a bundle member on a drive is counted
when its composed weight carries and signed by that weight, not by its own
modifier alone. The goal summary's `drives` block and the
`petri.tick.drive_carriers` gauge carry the corrected readings under
`drives-v3`; simulation trajectories, draws and every other reading are
unchanged.

## Non-Goals

- Counting bundle members as fan-outs: a bundle's members are not a fan-out
  (T25.F03).
- Learned (runtime) weights: the census reads genomes, not a runtime's
  learned values.
- The bundle census's `own_nonzero` count, which reads members' own
  modifiers by definition (`neighborhood/bundles.rs`).
- Signing VM `AddVote` drive paths, or any new drive reading or field.

## Inputs and Invariants

Source of truth: the [T30 row and its F25 note](../../roadmaps/t30-core-boundaries.md),
the user's "Add a census row" ([origin](../../progress/readings/t30-f21-f22-design-review.md#round-4)),
and the code. A drive path was defined by T11.F30
([archived spec](../../archive/program-1/specs/roadmap/t11-f30-kind-drives.md)).

Code facts the design rests on:

| Fact | Where |
| --- | --- |
| A member's genomic weight is `compose(own, scale, pattern) = scale * pattern + own`, the only composition formula | `genome/cgp/bundle.rs` `compose` |
| The genome resolves a sink edge's weight: its own weight when ungrouped, `compose` for a member at the sink's site | `genome/cgp/container.rs` `edge_weight` (`genomic_weight`, `sink_weight_table` read it) |
| The runtime votes with exactly that weight | `runtime/cgp/effects.rs` (debug assertion against `edge_weight`) |
| Members sit on drive sinks: a `Plain` bundle on any vote sink, `Drive(K)` included, and a `DirectionPair` bundle's facts at `Site::Drive`, pattern 1; members are born with own weight 0 | `bundle.rs` `plans`, `Wiring::pattern`; `mutation/graph/tests/bundle.rs` |
| The ring-rule census already reads `edge_weight` for every sink edge | `neighborhood/ring_rules.rs` |
| The drive census reads `own_weight()` in both its drive and fan-out arms, and its test oracle copies it | `neighborhood/drives.rs` `observe_graph_node`; `drives_tests.rs` `reference_census` |
| Consumers: the goal summary's per-case `drives` block, its census pins, and two telemetry gauges | `v3-cli/src/bench/drives.rs`, `bench/census_pins.rs` `cases[i].drives`, `v3-telemetry/src/metrics.rs` |
| The gate summary holds no `drives` block, and the goal comparison does not compare it | `docs/progress/features/t33-f01.json`; `bench/comparison.rs` `case_readings` |

Invariants:

1. **Drive path.** On a reachable Graph node, an edge into `Drive(K)` is a
   drive path for `K` exactly when its genomic weight
   `w = edge_weight(edge, ActionVote(Drive(K)), node.input_refs())` has
   `|w| > PATH_WEIGHT_FLOOR`; it is positive or negative by the sign of `w`.
   Members and ungrouped edges are read alike. `drive_carriers` follows from
   these paths and VM paths as today; VM `AddVote` paths are unchanged.
2. **Fan-out.** The definition is unchanged: ungrouped edges only, keyed by
   `(source, sign)` over a kind's direction sinks. The weight comes from the
   same `edge_weight` read, which for an ungrouped edge is its own weight, so
   every fan-out reading, the founder's `(4, 16)` among them, is unchanged.
3. **Version.** `DRIVES_VERSION` is `drives-v3`. `KindDrives`, `DriveCensus`
   and the `drives` block keep their fields.
4. **Nothing else moves.** Trajectories, draw streams, every other census and
   every pin are byte-equal to main. In `census_pins.rs` the three
   `REPORT_PINS` `cases[i].drives` literals (`i` in 0..3) move, since each
   hashes the whole block and its `version`; with `version` set back to
   `drives-v2`, a block's JSON differs from main's only in `drive_carriers`,
   `drive_edges` and its sign split, and only for kinds whose drive sinks
   carry a member. Any other moved literal is a defect.
5. **Pure structure.** The census reads genomes and cached reachability and
   executes no brain.

Research: no external prior art applies; this is a reader adopting its
domain owner's resolved view. Options weighed: the genome's `edge_weight`
(chosen: the owner's operation, already read by the ring-rule census and the
runtime table); a creature's runtime sink weight table (equal values, but
runtime state the census contract does not read); recomputing `compose` in
the census (a second copy of the genome's rule).

## Architecture

The feature touches the readers (`neighborhood/drives.rs`), which consume the
genome's resolved view, and two outer-crate formatters (`v3-cli` bench
`drives`, `v3-telemetry` gauges) that only project the census. The shared rule
it changes the reading of is a sink edge's genomic weight, owned by the
genome (`compose` in `genome/cgp/bundle.rs`; `edge_weight` and
`genomic_weight` in `genome/cgp/container.rs`). Its applying paths are the
runtime weight table (`sink_weight_table`, checked in
`runtime/cgp/effects.rs`), the ring-rule census (`ring_rules.rs`) and the
input-use ablation (`input_use/consumers.rs`); the census reuses
`edge_weight` and keeps no weight rule of its own. Deliberate readers of the
own modifier stay as they are: the bundle census's `own_nonzero`, the
learning baseline (`runtime/plasticity/learned.rs`) and the weight mutation
(`mutation/graph/operators.rs`). It pays no `docs/architecture.md` debt,
changes no boundary, and leaves that file unchanged.

## Telemetry

No signal is added. One existing gauge's reading changes by design.

| Signal | Kind | Source | Context carried |
| --- | --- | --- | --- |
| `petri.tick.drive_carriers` | gauge, sampled at the snapshot tick | `DriveCensus` over the living population: now counts a creature whose only drive path is a carrying bundle member | `petri.drive_kind`; no config value governs it |
| `petri.tick.drive_fanout_creatures` | gauge, sampled at the snapshot tick | `DriveCensus` fan-outs; reading unchanged (invariant 2) | `petri.drive_kind` |

In `telemetry/grafana/dashboards/petri-run.json`, the drive panels show a
series for every directed kind the gauges emit, with no hand list of kinds:
the descriptions say one series per directed action kind, and the
"Drive carriers by tick" panel takes its series from the
`petri_drive_kind` label rather than four fixed targets and mappings that
omit `pick_up` and `place` (audit A4).

## Verification Plan

**Question.** F25 claims the drive census counts and signs every drive-sink
edge, bundle members included, by the genome's composed weight with no
simulation change; a member on a drive that a focused test finds missed or
signed by its modifier, a changed fan-out reading, a moved pin other than
`cases[i].drives`, or a gate `deterministic` block or work counter that
differs from the epoch would show it wrong.

| Check | Declared | Reason |
| --- | --- | --- |
| Benchmark profiles | `gate` | The change is `v3-core` reader code, and the gate's deterministic blocks and work counters are the seconds-cost reading that simulation output and work are unchanged; the census runs outside the gate's timed region, and the drive readings themselves are answered by the focused tests and census pins in `make check`, so no goal reading could change a decision. |
| Slow tests (`make rust-test-slow`) | `not run` | No `crates/v3-lab` file changes, and the lab reads no drive census. |

## Implementation Tasks

- [x] `neighborhood/drives.rs`: read each sink edge's weight once through
  `edge_weight` with the node's input refs, for the drive arm (invariant 1,
  audit A1) and the fan-out arm (invariant 2, A2); the module doc defines a
  drive path by genomic weight, members included, and names
  `DRIVES_VERSION`, now `drives-v3` (invariant 3, A3).
- [x] `neighborhood/drives_tests.rs`: the reference oracle reads
  `edge_weight`; member cases on drive sinks for both `Plain` and
  `DirectionPair` wirings; the property test's populations include such
  members.
- [x] `v3-cli/src/bench/drives.rs`: module doc names `DRIVES_VERSION`; the
  block test expects `drives-v3`.
- [x] `v3-cli/src/bench/census_pins.rs`: re-pin the three
  `cases[i].drives` literals, with a header line naming T30.F25, the
  version change and which blocks' counts moved (invariant 4).
- [x] `v3-telemetry/src/metrics.rs`: the `drive_carriers` doc names
  `DRIVES_VERSION` (A3); the dashboard's drive panels (Telemetry, A4).
- [x] Close: check the T30.F25 row.

## Verification

- [x] Focused tests: `cargo test -p v3-core neighborhood::drives` and
      `cargo test -p v3-cli bench::drives` pass, covering: a member with own
      weight 0 and a carrying bundle term is a drive edge signed by its
      composed weight; a member whose bundle term outweighs an
      opposite-signed modifier is signed by the composed weight; a member
      whose terms cancel below the floor is no path; a carrying
      `DirectionPair` facts member is a drive edge and still no fan-out; the
      one-pass census equals the reference on populations with members.
      Counts in the [readings](../../progress/readings/t30-f25.md).
- [x] Pins: `git diff 5351992d8 -- crates/v3-cli/src/bench/census_pins.rs`
      changes the three `cases[i].drives` literals and the header only; each
      block's JSON diff against main is in the readings.
- [x] Dashboard: the "Drive carriers by tick" panel has one
      `petri_drive_kind`-keyed carrier target and no per-kind target or
      mapping, and renders one series per `DirectedVoteKind`;
      `scripts/telemetry-dashboards-check` passes. Readings in the
      [readings](../../progress/readings/t30-f25.md).
- [x] `make check` exit 0 on the final code (tested commit `1a962a97b`).
- [x] Gate: summary at `docs/progress/features/t30-f25.json`, local raw hash
      and byte count checked, series entry points to it, no full report
      staged.

## Performance and Goal Impact

**Predeclaration — written before the run.** No mechanism is added. The
census resolves a member's pattern where it read a field; it runs after the
gate's timed region and at telemetry snapshots, which the gate does not
take, so the gate measures no census cost and no compute change is expected
in either direction. The gate is compared against the current epoch at the standard
thresholds with no re-pin: every `deterministic` block and all work counters
are expected identical (the gate summary holds no `drives` block), a
differing block is a defect, and a compute regression past the threshold
goes to the spec owner, not to acceptance. The drive readings move by design and
in no fixed direction: a member whose modifier is off the floor but whose
composed weight cancels drops out, one whose bundle term carries joins, so
`drive_edges` and `drive_carriers` may rise, fall or hold and the sign split
may change; fan-out readings do not move. The goal profile is not run (Verification Plan); the next goal
summary's `drives` blocks carry `drives-v3`, which the goal comparison does
not compare, so a later reading against a `drives-v2` epoch names the change
by its version.

**Measured verdict.** Gate (`make bench PROFILE=gate FEATURE=t30-f25`, run at `db61b78bd`):
CLI exit 0 (summary `cli_exit.code`), outer exit 0 (from the specialist's `gate.log`), `severe`
false, no counter flagged, against both the `t27-f02` epoch and the previous
reading `t33-f01`. All nine per-creature-tick counters delta 0.000000%, and
the whole `deterministic` block equals both references', as predeclared. No
re-pin. Raw 195,429 bytes (sha256 `f670250a...6c26c1`), summary 49,594 bytes.
Wall-clock fields are informational. Series entry appended to the `gate`
`closed` list.

- Summaries of the declared profiles: [gate](../../progress/features/t30-f25.json).
- Full readings: [`docs/progress/readings/t30-f25.md`](../../progress/readings/t30-f25.md).

## Success Criteria

- [x] Every drive-sink edge, member or ungrouped, is counted and signed by
      its genomic weight in the drive census, the goal summary's `drives`
      block and the drive-carrier gauge, under `drives-v3`.
- [x] Fan-out readings, every other pin and the gate's deterministic blocks
      are unchanged.

## Notes for AI Agents

- Decision: audit rows A1–A4 of the [readings](../../progress/readings/t30-f25.md) are in-feature.
- Cost: `/usage` totals not recorded at closure (user command, pending); implementer 2 passes with 2 and 2 advisor consults; 0 spec-owner resumes after Plan; 2 Codex challenge rounds, final `ready`; final review findings: correctness 0, design 0, code health 0.
