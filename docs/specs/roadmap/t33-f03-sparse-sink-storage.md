# T33.F03 — Sparse Sink Storage Behind the Whole Catalog

**Status**: In Progress
**Last updated**: 2026-11-05
**Feature**: T33.F03
**Track**: [T33 — Simulation Throughput](../../roadmaps/t33-simulation-throughput.md)

## Goal

A node stores only the sinks it wires: a Graph node's genome holds its wired
sink records (a sink with at least one edge) in catalog order and a
136-entry index table, while the 136-slot catalog stays the logical surface every
reader, sampler, serializer and trace sees, and the effects pass visits wired
sinks only. Every seeded run stays byte-identical, and the memory a goal
world's population retains at tick 2,000 falls by at least
`(136·G − W) × 32 − 144·G` bytes (`G` Graph nodes, `W` wired sinks in that
population): the records it no longer stores, less one index table per
Graph node.

## Non-Goals

- No change to the runtime weight table (T33.F02's flat table stays as it is).
- No change to the catalog itself (`OutputSinkKind`, `catalog_index`,
  `FIXED_SINK_COUNT`), the JSON wire, any fixture file, the server's wire
  types, mutation sampling, config or defaults.
- `OriginRows` (`genome/learning.rs`) keeps one origin row per catalog
  sink; it is transient, built per edit.
- No change to `v3-lab` or `v3-server`: the logical reads keep their call
  sites compiling unchanged.

## Inputs and Invariants

- Row and track notes: [T33](../../roadmaps/t33-simulation-throughput.md)
  F03 row, the "F03 rule today", "Savings" and "Boundaries" notes, and the
  track's fifth to seventh success criteria. Design review of the rows:
  [t33-f02-f03-design-review.md](../../progress/readings/t33-f02-f03-design-review.md).
- Evidence: [creature memory note](../../strategy/creature-memory-research-2026-11-04.md)
  §2 (`OutputSinks` is 136 × 32 B per Graph node, 33% of the live heap, with
  3.4 wired per node) and §3 option 1.
- Dependency output (T33.F02, Complete): the runtime weight table is one
  `Box<[f32]>` per mesh node in catalog-sink then edge order. F02's memory harness
  (`v3-cli profile-ticks --goal-world <name> --ticks 2000 --hold`) and the
  readers' `BrainTotals` (`neighborhood/population.rs`) are on main; the
  gate and goal epoch baselines are `t27-f02`, which main reproduces.
- Rule today: `OutputSinks(Vec<OutputSink>)` holds exactly the 136 catalog
  records in catalog order (validated on deserialization since T30.F12) and
  reads as a slice through `read_only_list!` (`Deref<Target = [OutputSink]>`);
  every container primitive writes a slot in place; `enters_visit`,
  `edge_sites`, `sink_weight_table`, `members` and the effects pass walk all
  136 slots.
- Rule after: `OutputSinks` stores the wired records only, sorted by catalog
  index, in an exactly sized boxed slice (`Box<[OutputSink]>`, empty for
  `w = 0`), and a boxed 136-entry index table (`Box<[u8; FIXED_SINK_COUNT]>`)
  whose entry `i` is the position of catalog sink `i`'s record or `u8::MAX`
  when it is unwired, so a lookup by catalog index is one table read. The two
  boxes keep `OutputSinks` at today's 24 inline bytes, so no `NodeGenome`
  (VM nodes included) grows. Its reads are logical:

  | Read | Result |
  | --- | --- |
  | `len()` | `FIXED_SINK_COUNT`, always |
  | `iter()`, `IntoIterator for &OutputSinks` | all 136 records in catalog order, an unwired kind as its empty record from one shared, process-wide catalog of 136 empty records |
  | `Index<usize>`, `get(i)` | the record at catalog index `i` (stored or shared empty); `Index` panics and `get` returns `None` at or above 136 |
  | `wired()` | the stored records, in catalog order, each with its catalog index |
  | `Debug` | a list of the 136 records in catalog order, the text today's derive prints |
  | `Serialize` / `Deserialize` | the whole catalog, as today; deserialization validates it as T30.F12 does and keeps the wired records |
  | `PartialEq` | equal exactly when the stored records are equal, which is logical equality |

  `CgpGraphBackendDef::sink(kind)` reads through `Index`.
- Invariants:
  1. Storage: a stored record has at least one edge, records are strictly
     ascending by catalog index, and the index table names exactly the
     stored records at their positions; every edit keeps all three, checked
     by a debug assertion at the edit path's exit. A Graph node with `w`
     wired sinks stores exactly `w` records in one block of
     `w × size_of::<OutputSink>()` bytes (none when `w = 0`) and one
     136-byte table, so an unwired sink costs one index entry, the genome
     half of the track's fifth criterion.
  2. One edit path: every sink edit inside the container goes through one
     private operation by catalog index that materializes the empty record
     of that kind when absent and drops the record when its inputs end
     empty, rebuilding the records box and shifting the table's later
     positions (audit A2); an edit of an existing occurrence never
     materializes.
  3. Logical surface unchanged: for any graph, `len`, `iter`, `Index`,
     `get`, `sink(kind)`, `edge_sites`, `edge_at`, `surface_edges`,
     `sink_surface`, `can_learn`, `members`, `enters_visit`,
     `sink_weight_table`, the `EdgeOccurrence` surface indices, the `Debug`
     text and the JSON are those of the 136-record catalog list `iter()`
     yields, as the dense layout computed them.
  4. Mutation stream unchanged: `pick_random_surface` keeps its domain
     `0..compute + 136` (pinned by
     `pick_random_surface_draws_uniformly_over_compute_nodes_and_every_sink`
     and `pick_random_surface_matches_the_reference` in
     `mutation/graph/operators.rs`); no operator's logic changes.
  5. Trace unchanged: the tracer still receives one `on_sink` per catalog
     slot in catalog order, `wired = false` with empty inputs and zero sums
     for an unwired slot (audit A4).
  6. Nothing a run produces changes: `legacy_default_short_run_identity`
     (`crates/v3-core/tests/baseline_worlds.rs`), the census pins
     (`crates/v3-cli/src/bench/census_pins.rs`), the tick-trace tests and
     `crates/v3-core/tests/reproducibility.rs` hold without a re-pin.

## Architecture

Owners against [`docs/architecture.md`](../../architecture.md): the genome
(section 3 row 5; the Graph is the aggregate root, `CgpGraphBackendDef` in
`genome/cgp/container.rs`) owns the sink records, their storage and the rule
"a Graph's sinks are the whole catalog", and keeps that rule as its logical
read view. The paths that apply or interpret the rule reuse that view
unchanged: mutation's surface draw (`pick_random_surface`,
`mutation/graph/operators.rs:309`, and `add_edge`'s sink class at `:562`),
runtime's effects pass and weight table (`runtime/cgp/effects.rs`,
`runtime/state.rs`, section 3 row 7, which walks `wired()`), the tracer
contract (`runtime/cgp/tracer.rs`), the readers' censuses
(`neighborhood/population.rs`, `drives.rs`, `ring_rules.rs`, `steering.rs`,
`input_use/consumers.rs`), the genome's analyses, the server's brain and
genome views (`v3-server/src/transport/brain.rs:577`, `genome_wire.rs`),
the bench census pins and the lab. No reader outside the container learns
the storage shape (rule 1). The catalog vocabulary (`OutputSinkKind` and its
catalog map, `genome/cgp/mod.rs`) is unchanged. No known debt is paid or
used, no boundary changes, and `docs/architecture.md` needs no edit.

## Telemetry

Not applicable: the storage change alters nothing a run observes, no
counter, span, record, trace or config value; the memory reading uses
F02's `profile-ticks` harness unchanged.

## Verification Plan

**Question.** Does storing only wired sink records keep every logical read,
the wire, the `Debug` text, the mutation stream and the trace unchanged, so
no trajectory, pin or trace moves and the cognition phase does not slow,
while a goal world's population retains at least
`(136·G − W) × 32 − 144·G` fewer bytes? A moved pin or deterministic block,
two logical reads that disagree, a cognition pair median above 1.05, or a
memory fall below that floor shows it wrong.

| Check | Declared | Reason |
| --- | --- | --- |
| Benchmark profiles | `gate + goal` | the track's sixth criterion requires the gate and goal trajectories unchanged, which only the goal profile's deterministic comparison shows on the three goal worlds, and the gate shows the tick-loop cost. |
| Memory reading | held `profile-ticks` on each goal world at tick 2,000, merge-base build against feature head | the track's sixth criterion reads the population's retained memory at the same tick on both builds, which no profile records. |
| Cognition pairs | T24.F02 pair method on the three goal worlds | the track's F03 verification note re-measures the cognition phase, the phase whose effects pass and visit test this feature changes, expecting no regression; the gate reads only its own workload. |
| Slow tests (`make rust-test-slow`) | `not run` | the feature changes no `crates/v3-lab` file (Non-Goals); a diff that touches one returns to the spec owner to declare `run`. |

Run `cargo test -p v3-core --test viability` first (tick-loop code
changes). No mutation gate (no operator logic changes; invariant 4's tests
cover the sampling domain) and no lab.

**Memory reading** (track criterion 6), F02's method:

| Item | Declared |
| --- | --- |
| Builds | parent `v3-cli` from a detached scratch worktree of the merge base outside the feature worktree (removed afterwards), feature `v3-cli` from the head, both release builds under `scripts/bench-wait` |
| Run | per world and build, one process at a time, no other measurement, build or test process on the host: `v3-cli --telemetry off profile-ticks --goal-world <name> --ticks 2000 --hold` with stdin held open |
| Readings | `vmmap --summary <pid>` first, then `heap -s <pid>` ("All zones" bytes in use), `ps -o rss= -p <pid>` and `sysctl vm.swapusage` |
| Identity | `G`, `W` and the population from the `Holding:` line are identical on both builds, and the population equals the goal summary's `final_population` |

**Cognition pairs**:

| Item | Declared |
| --- | --- |
| Builds | the memory reading's two release builds |
| Workload per run | `scripts/bench-wait <v3-cli> bench --profile sweep --config experiments/worlds/<recipe>.json --ticks 500 --seeds <recipe seed> --threads 8 --telemetry off --out <scratch>/<world>-<side>-<i>.json --summary-out <scratch>/<world>-<side>-<i>-summary.json` for `orchards-in-grassland` (11), `canyon-country` (22) and `confluence` (33); both sides' report config digests equal |
| Reading | `environment.phase_wall_clock_ms_per_seed[0].cognition_ms` / ticks; pair ratio `r = feature / parent` |
| Pairs | 4 per world, order alternating pair by pair, no other build, test, server or measurement running; a failed or killed run voids its pair |
| Verdict | pass: at least 3 valid pairs per world and median `r ≤ 1.05` on every world. Fail: one remediation pass by the implementer, then one rerun; a second fail is a user blocker. Inconclusive (under 3 valid pairs on a world): rerun that world once on a quiet host; a second inconclusive is a user blocker, never a waiver |

## Implementation Tasks

- [x] Sparse storage and logical reads (audit A1): `OutputSinks` per the
  "Rule after" table; the `read_only_list!` façade over it is removed; the
  container's own reads use `wired()` or the logical reads.
- [x] One sink-edit path (audit A2, invariant 2): every container primitive
  that edits a sink's inputs goes through it, including `with_sink_inputs`
  with empty inputs (which drops the record); whole-graph edge loops
  (`for_each_edge_mut`, `drop_bundle_record`, `take_members`) reach the
  stored records only.
- [x] Walks over wired records (audit A3): `enters_visit`, `edge_sites`,
  `sink_weight_table`, `members`, `validate_graph` and
  `check_local_invariants` walk the stored records with their catalog index;
  the effects pass walks `wired()` and reports unwired slots to the tracer
  around them (audit A4, invariant 5).
- [x] Call sites that read storage positions move to the logical reads,
  keeping their assertions: the `genome/cgp/mod.rs` catalog tests read
  ranges through `iter()`, and the container's private test fixtures that
  index the dense storage (`container_tests.rs`, the merge and partition
  reference tests among them) read by catalog index through the logical
  reads; every site outside the container compiles unchanged.
- [x] Tests: a property test that applies random sequences of the
  container's public sink and bundle edits to a graph and asserts after each
  edit that invariant 1 holds and that invariant 3's reads agree with the
  136-record list `iter()` yields: `Index`, `get` and `sink(kind)` with its
  entries, `wired()` with its non-empty entries and their indices,
  `edge_sites` with the dense enumeration of its edges, `Debug` with that
  list's `Debug`, and the JSON with that list serialized, which also
  deserializes back to an equal graph; unit
  tests that an unwired kind reads as its empty record of that kind, that
  pushing into an unwired kind materializes it and removing its last edge
  drops it, that a JSON round trip of a sparse graph emits all 136 sinks
  and rebuilds the same records, and that a node with `w` wired sinks
  stores `w` records; the effects pass's tracer still records 136 sinks
  (`runtime/traced_mesh.rs` test).

## Verification

- [x] `cargo test -p v3-core --test viability` -> passed before the gate.
- [x] Focused tests (the property and unit tests above) and
      `cargo test -p v3-core` -> passed, with the identity hash, census pins,
      tick-trace tests and reproducibility unchanged and not re-pinned.
- [x] `cargo check --workspace --all-targets`, `cargo fmt --all --check`,
      `make rust-clippy`, `make roadmap-check`, `make clone-check` -> exit 0
      after the `simplify` pass; see the [readings](../../progress/readings/t33-f03.md).
- [ ] `make check` -> exit 0 at the tested commit.
- [x] Gate and goal summaries stored at `docs/progress/features/t33-f03-sparse-sink-storage.json`
      and `t33-f03-sparse-sink-storage-goal.json`, local raw hash/byte count and verification
      time checked, series entries point to them, no new full report staged.
- [x] Memory reading and cognition pairs in the readings file: floor and pairs pass; residency
      unmet after the retake, closed by the user's acceptance (Exception note).

## Performance and Goal Impact

**Predeclaration — written before the run.** No natural analog: a storage
change with no rule change. Gate and goal run against the `t27-f02` epoch
baselines; every deterministic block is identical (any difference is a
defect, not a re-pin) and no compute regression is expected: `enters_visit`
and the effects pass walk the wired records instead of 136 slots, and a
lookup by catalog index stays one read.

Memory: on each goal world (Orchards seed 11, Canyon seed 22, Confluence
seed 33) at tick 2,000, held at the merge base and at the feature head on
the same host, both processes hold identical deterministic simulation state
apart from the sink storage and the wall-clock phase timings, so the
difference of their malloc bytes in use (`heap -s`, "All zones") is the
memory the population's representation retains; it is resident when
`vmmap --summary` reports no swapped or compressed malloc pages in either
process (a reading with any is retaken once with more free host memory;
an unmet condition after the retake goes to the user). That difference is
at least `(136·G − W) × 32 − 144·G` bytes, the track's floor: each Graph
node drops its 136-record block, stores `w` records in one exact block and
adds one 136-byte index table, counted at 144 bytes for the allocator's
16-byte quantum; the F02 census at tick 2,000 (`G` 18,707 / 6,796 /
11,563, `W` 162,906 / 62,650 / 96,264) puts the floor near 73 MB on
Orchards, 27 MB on Canyon and 46 MB on Confluence, and the fall is
expected a little above it. RSS is reported with no bound.

Cognition: median pair ratio at most 1.05 on every goal world.

**Measured verdict.** Gate and goal (exit 0): `severe` false, every deterministic block
identical. Malloc bytes in use fall by 87.3 / 31.6 / 54.1 MB (floors 73.5 / 26.6 / 45.6 MB);
cognition median `r` 0.601 / 0.929 / 0.866. Residency unmet after the retake (swapped malloc
pages), so resident memory is not established; the user accepted closure without a further
retake (Exception note).

- Summaries of the declared profiles: [gate](../../progress/features/t33-f03-sparse-sink-storage.json),
  [goal](../../progress/features/t33-f03-sparse-sink-storage-goal.json).
- [Readings](../../progress/readings/t33-f03.md).

## Success Criteria

- [ ] A Graph node stores exactly its wired sink records in catalog order,
      in one exact block, beside one 136-entry index table, and every sink
      edit keeps both through one edit path.
- [ ] Every logical read, the `Debug` text, the JSON wire, the mutation
      stream and the tick trace equal the dense catalog's; the identity hash,
      census pins, tick-trace tests and reproducibility hold without a
      re-pin, and the gate and goal deterministic blocks equal the epoch
      baselines'.
- [ ] The effects pass visits wired sinks only, and the cognition pair
      median is at most 1.05 on every goal world.
- [ ] On each goal world at tick 2,000 the resident memory the population
      retains, read as the difference of malloc bytes in use between the
      merge base and the feature head holding identical deterministic
      simulation state, with no malloc page swapped or compressed, falls by
      at least `(136·G − W) × 32 − 144·G` bytes, with process RSS reported
      beside it.

## Notes for AI Agents

- Decision: preparatory refactor A1 (readings audit): sparse `OutputSinks`
  with logical reads replaces the dense catalog and its slice façade;
  Implementation Task 1.
- Decision: preparatory refactor A2: one private sink-edit operation that
  materializes and drops records; Implementation Task 2.
- Decision: preparatory refactor A3: the container's walks and the effects
  pass visit stored records only; Implementation Task 3.
- Decision: preparatory refactor A4: the effects pass reports unwired
  catalog slots to the tracer around the wired records, so the trace keeps
  its per-slot shape without fixing the production loop's; Implementation
  Task 3.
- Exception: the memory residency condition failed on the first attempt
  and the retake; the user accepted closure on the bytes-in-use reading
  without a further retake: "I changed my mind, it's good to merge without
  the retest" (user decision, 2026-11-05).
