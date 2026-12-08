# T30.F11 — Operators Report Their Own Edits

**Status**: Complete
**Last updated**: 2026-11-01
**Feature**: T30.F11
**Track**: [T30 — Core Boundaries](../../roadmaps/t30-core-boundaries.md)

## Goal

Offspring mutate exactly as before, with every brain edit reporting what it
changed and the container keeping its own member order. The engine reads the
node an event added and the node it removed from the event's report, never
from a genome clone or an id list compared across the event. Bundle members
are inserted by one ordered merge per sink, so building a wide bundle is
linear and the widest-queue fixture builds through `add_bundle`. Bundle
creations are one `BundleCreations` type from the event to the run totals,
and the genome owns the wiring keys. Every pin, deterministic block and
existing test value is identical to main's; any that moves is a defect.

## Non-Goals

- The gate's own snapshot in `apply_gated` stays (T30.F05 invariant 4).
- No operator beyond the three the added-node census counts today reports an
  added node; the census's coverage, keys and values do not change.
- `CreatureGenome.nodes` stays public and `InheritanceMapping` keeps
  positional node indices (T30.F17 decides both).
- No change to which members a bundle has, their order, weights, seeds or
  any draw.

## Inputs and Invariants

Inputs: the T30 row and its F11 Notes entry (user, 2026-10-27), the F16 note
(F11 edits how the engine collects the added node's world inputs) and the
F17 note (F05, F11, F17 change the engine's genome handling in that order),
the [F05 spec](t30-f05-genome-owns-its-analysis.md) invariant 4 (the gate),
`docs/architecture.md` rules 1, 4 and 6, and the code on `f7e1757dc`. Code
sites, options weighed and the preparatory audit (A1–A6):
[readings](../../progress/readings/t30-f11.md). The note's "summed by hand
in `simulation/actions/reproduction.rs`" is `SimStats::fold_mutation_summary`
(`simulation/stats.rs:597-604`), which `reproduction.rs:348` calls.

Invariants:

1. **The event report names its node edits.** `EventReport`
   (`mutation/event.rs`) gains two fields: `added_node` indexes the genome
   after the event, `removed_node` the genome before it:

   | Field | Set by | Value |
   | --- | --- | --- |
   | `added_node: Option<usize>` | `Topology.AddNode`, `Topology.SpliceNode` | the appended detour's index, returned by `CreatureGenome::splice_node` beside its mapping |
   | | `Graph.AddInternalGraphNode` | `node_idx`, the Graph node that gained the compute node |
   | `removed_node: Option<usize>` | `Topology.RemoveNode` | the index it passed to `remove_node` |

   Every other operator leaves both `None`, the copy operators and
   `AddRouteTarget`'s detour included: the added-node census counts these
   three operators only, and the field's doc comment says so.

2. **The engine reads the report.** After a committed event the engine
   records the added node through one `MutationSummary` method that takes
   the operator and the node's declarations and makes today's two calls with
   today's arguments: the class set (`None` when the node declares nothing)
   and the deduplicated, ordered world-input keys, an empty list included, so
   an operator entry with an empty world-input map appears exactly where it
   appears today. `SelectedEvent.tracked_before`, its
   `WORKAROUND(T30.F11)` marker, `operator_requires_added_node_input_tracking`,
   `collect_added_node_input_classes` and
   `collect_added_node_world_inputs_for_operator` are deleted; the two
   classification helpers move beside the summary method.

3. **Membership follows the reported removal.**
   `BirthMembership::observe_event` takes the reported `removed_node` instead
   of the id list and the nodes; with `None` it does nothing, with
   `Some(i)` it applies today's removal repair at `i`. A debug assertion in
   the engine checks that the node count fell by one exactly when a removal
   was reported. The `node_ids` list stays for target recording (T13.F01).

4. **The container keeps its member order.** `insert_member`'s per-member
   scan and `Vec::insert` become one ordered merge per sink: a batch of
   members (edge, site, origin) is grouped by sink, ordered by member key,
   and merged with the sink's existing I10 run (independent prefix, then
   members ascending by `(BundleId, field)`) in one pass over the sink's
   edges and its origin row. `add_bundle` and `relocate_bundle_in` call it.
   `take_members`, which `relocate_bundle_in` and `remove_bundle` call,
   partitions each sink's edges and origin row in one pass instead of one
   `Vec::remove` per member, keeping both the kept and the taken order. The
   resulting edge vectors, origin rows and taken lists are identical to
   today's. The widest-queue fixture
   (`the_widest_queue_bundle_lists_every_coordinate_present`) builds its
   bundle with `add_bundle` and its marker is deleted.

5. **One creation-count type.** `BundleCreations` (`mutation/event.rs`) holds
   `u64` counts by wiring and creation form and offers record, merge, an
   emptiness test and iteration in wiring-then-form key order:

   | Today | After |
   | --- | --- |
   | `BundleEdits.created: [[u8; 2]; 3]` | `BundleCreations` |
   | `MutationSummary.bundles_created_by_operator: HashMap<_, [[u32; 2]; 3]>` and the nested sum in `record_bundle_edits` | `HashMap<_, BundleCreations>`, merged; an all-zero event still adds no entry |
   | `SimStats.bundles_created_total: HashMap<_, [[u64; 2]; 3]>` and the nested sum in `fold_mutation_summary` | `HashMap<_, BundleCreations>`, merged |
   | telemetry's nested sum over operators (`metrics.rs:788-797`) | a merge over operators; the six `petri.run.bundles_created` series and their labels unchanged |
   | bench's zips with `WIRING_KEYS` and `FORM_KEYS` (`bench/bundles.rs:156-172`) | the type's keyed iteration; the `created` block unchanged |

6. **The genome owns the wiring keys; mutation owns the forms.**
   `wiring_index` and `WIRING_KEYS` move to `genome::cgp` as `Wiring::index`
   (a `const fn`) and `Wiring::KEYS`, with no re-export left in `mutation`;
   the readers' `WIRING_COUNT` and `RING` and every other caller read them
   there. `CreationForm` becomes public in `mutation::event` with
   `ALL`, its index and `as_key` (`uniform`, `randomized`), and `FORM_KEYS`
   is deleted.

7. **Behavior preserved.** The draw-stream hash
   (`engine/draw_stream_tests.rs`, `7_718_928_622_008_345_552`),
   `tests/reproducibility.rs`, `tests/viability.rs`, the bench census pins
   (`v3-cli/src/bench/census_pins.rs`, `BUNDLE_PINS` among them), the
   telemetry family tests and every existing assertion pass unchanged. Tests
   move with their code and none is deleted or ignored, except that
   `graph_add_internal_node_reads_inputs_of_the_graph_that_grew_not_the_first_graph`,
   whose subject (the diff) is deleted, becomes a test of the same property
   through the report: an `AddInternalGraphNode` on the second of two Graph
   nodes records the second node's classes.

## Architecture

Owners touched: `mutation` (the engine, the topology and Graph operators,
`EventReport`, `BundleCreations`, `CreationForm`, the summary), the genome
(`splice_node`'s return, `Wiring`'s index and keys, the container's ordered
member insertion), `simulation` (`SimStats::fold_mutation_summary`), the
readers (`neighborhood/bundles.rs` imports) and two outer crates
(`v3-telemetry` metrics and `v3-cli` bench format the type). No debt in
section 5 is paid or added and no boundary moves, so `docs/architecture.md`
is unchanged. Rules applied: rule 1, the container owns its member order
(`add_bundle`, `relocate_bundle_in`) and the genome owns the wiring keys its
`Wiring` defines (today read from `mutation::event` by
`neighborhood/bundles.rs:19` and the outer crates); rule 4, the operator that
applied an edit reports it, and the engine only records; rule 6, the census
derives from the committed event's report. Every import goes down the
section 3 order: readers and outer crates read `genome::cgp` and
`mutation::event`, simulation reads `mutation`. The gate's snapshot is the
F05 design, not a debt. The `WORKAROUND(T30.F17)` on `CreatureGenome.nodes`
is used unchanged: the engine still reads `genome.nodes[i].input_refs()` and
the node count, which T30.F17 moves behind accessors.

## Telemetry

No signal is added or removed; existing families keep their names, labels
and values.

| Signal | Kind | Source | Context carried |
| --- | --- | --- | --- |
| `petri.run.bundles_created` | counter (six series, `petri.wiring` x `petri.form`) | `SimStats.bundles_created_total`, now `BundleCreations`, merged over operators | unchanged |
| `petri.run.mutation_added_node_input_classes_by_operator`, `petri.run.mutation_added_node_world_inputs_by_operator` | counter | the committed event's `added_node` declarations, through the one summary method | unchanged |

## Verification Plan

**Question.** Does every mutation draw, genome, census and run total stay
identical while the engine stops cloning genomes and the container stops
scanning per member? A moved deterministic block, pin or the draw-stream hash
shows it wrong.

| Check | Declared | Reason |
| --- | --- | --- |
| Benchmark profiles | `gate` | the change touches the per-birth mutation path in the tick loop and removes work from it, and the gate's deterministic block answers "unchanged" while its work counters show the cost; no population reading is in question |
| Slow tests (`make rust-test-slow`) | `not run` | nothing in `crates/v3-lab` changes |

## Implementation Tasks

- [x] Decision A1, A6: `EventReport.added_node` and `removed_node`; `splice_node` returns the detour's index; the three census operators and `RemoveNode` set them (invariant 1).
- [x] Decision A1: the engine records the added node through one summary method; `tracked_before`, the five diff and predicate functions and the engine's `WORKAROUND(T30.F11)` go (invariant 2).
- [x] Decision A6: `BirthMembership` takes the reported removal; the engine's debug count check (invariant 3).
- [x] Decision A2: the ordered per-sink merge in `add_bundle` and `relocate_bundle_in` and the one-pass `take_members`; the widest-queue fixture builds through `add_bundle` and its `WORKAROUND(T30.F11)` goes (invariant 4).
- [x] Decisions A3–A5: `BundleCreations`, `Wiring::index`/`Wiring::KEYS`, public `CreationForm` with `ALL`/`as_key`; event, summary, stats, telemetry and bench read them; `wiring_index`, `WIRING_KEYS`, `FORM_KEYS` go (invariants 5, 6).
- [x] At closure, the T30 F11 note drops the paid items and `scripts/roadmap-check.mjs` finds no `WORKAROUND(T30.F11)` marker.

## Verification

Command results and test names are in the readings' [verification tables](../../progress/readings/t30-f11.md#verification-on-the-final-code-2026-11-01).

- [x] The viability gate passes on the final code (30 tests).
- [x] Mutation draws, genomes, censuses and run totals are unchanged: the draw-stream pin, reproducibility, membership and container tests (`v3-core`), the census pins with `BUNDLE_PINS` (`v3-cli`) and the telemetry families (`v3-telemetry`) pass with no pin edited.
- [x] Invariant 2's census observable: an applied `AddNode` and `SpliceNode` each record class `None` and an empty world-input entry for their operator, and `AddInternalGraphNode` records the grown node's classes and world inputs.
- [x] Invariants 3 and 4: `removed_node` is set exactly on a topology removal, and the proptest `the_merge_and_partition_equal_one_member_at_a_time` equates the per-sink merge and one-pass partition with one-at-a-time insertion and removal.
- [x] No `WORKAROUND(T30.F11)`, `tracked_before`, `WIRING_KEYS`, `FORM_KEYS` or `wiring_index` remains in `crates/`.
- [x] The workspace builds for all targets, is formatted and is clippy-clean (`make rust-clippy`).
- [x] `make check` -> exit 0 at tested commit 1632da887.
- [x] Gate: summary stored at `docs/progress/features/t30-f11.json`, local raw hash, byte count and verification time checked, series entry points to the summary, no new full report staged.

## Performance and Goal Impact

**Predeclaration — written before the run.** No mechanism is added. The
change removes one whole-genome clone per attempt of `AddNode`, `SpliceNode`
and `AddInternalGraphNode` (discarded attempts included) and two genome
diffs per committed one, and makes bundle construction linear; bundles at
production widths hold a few dozen members at most, so no measurable cost
change is expected in either direction. The gate is compared against the
current epoch at the standard thresholds with no re-pin; every deterministic
block and all nine work counters are expected identical, a differing block
is a defect, and a compute regression past the threshold goes to the spec
owner, not to acceptance. No indicator can move; the goal profile is not run
(Verification Plan).

**Measured verdict.** The gate passes against the current epoch at the standard thresholds: CLI and outer exit 0, `severe=false`, every deterministic block and all nine work counters identical (0.000000% delta, all `ok`), so no defect and no spec-owner escalation. Raw report 161484 bytes (sha256 `991a9f11...cad5`) under ignored `.bench-artifacts/t30-f11/`; details in the readings file.

- Summary: [gate](../../progress/features/t30-f11.json).
- Full readings: [`docs/progress/readings/t30-f11.md`](../../progress/readings/t30-f11.md).

## Success Criteria

- [x] No engine path clones or compares genomes or id lists to learn what an event changed; the event report carries it.
- [x] Building or relocating a bundle is one merge per sink, and no test writes `add_bundle`'s records by hand.
- [x] Bundle creations are one type from event to telemetry, and the genome owns the wiring keys.
- [x] Every pin, deterministic block and existing assertion is identical to main's.

## Notes for AI Agents

- Decision: only `Topology.AddNode`, `Topology.SpliceNode` and `Graph.AddInternalGraphNode` report `added_node`, the census's coverage on main; widening the census to the copy operators is a counter-definition change for its own row.
- Decision: the bundle.rs drift fingerprint in `frontend/src/components/inspector/petriVizDrift.test.ts` is re-pinned; the diff adds only `Wiring::KEYS` and `Wiring::index`, so the composition the renderer mirrors is unchanged.
- Cost: `/usage` totals not collected (unattended run); implementer passes 3 (build, self-review, fingerprint remediation) with 3, 2 and 1 advisor consults; spec-owner resumes after Plan 0; Codex challenge rounds 3, final verdict `ready`; final review findings lens1 0, lens2 0, lens3 0.
