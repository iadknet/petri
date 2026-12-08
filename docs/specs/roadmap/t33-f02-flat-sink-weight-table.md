# T33.F02 — Flat Sink Weight Table

**Status**: Complete
**Last updated**: 2026-11-04
**Feature**: T33.F02
**Track**: [T33 — Simulation Throughput](../../roadmaps/t33-simulation-throughput.md)

## Goal

One row of weights per brain node: a creature's runtime state holds every
sink edge's genomic weight in one contiguous table per Graph node instead of
a 136-entry row of boxed slices, so a creature stops paying a 2,176-byte row
per Graph node for slots it never wired, while the effects pass reads the same
weight bits in the same order and every seeded run stays byte-identical. The
population's retained memory on each goal world falls by at least the saving
the wired-sink census implies, read at the same tick on both builds.

## Non-Goals

- Sparse genome sink storage, wired-sink-only iteration of the effects pass,
  and the tracer's per-slot walk: T33.F03.
- Any change to the genome, its JSON wire, `Debug` output, mutation sampling,
  tick traces, a config field or a default.
- The note's lower-ranked candidates (compact learner records, out-of-line
  edge learning, an on-demand action log).
- A memory reading of the live world or a memory figure in the benchmark
  summaries.

## Inputs and Invariants

- Row and track notes: [T33](../../roadmaps/t33-simulation-throughput.md)
  F02 rows, the "F02 rule today" and "Savings" notes, and the track's fifth
  to seventh success criteria. Source quotes and design review:
  [t33-f02-f03-design-review.md](../../progress/readings/t33-f02-f03-design-review.md).
- Evidence: [creature memory note](../../strategy/creature-memory-research-2026-11-04.md)
  §2 (`GraphRuntimeState::sink_weights[node]` is 136 × 16 B descriptors per
  Graph node, 18% of the live heap) and §3 option 2.
- Rule today: `GraphRuntimeState::sink_weights` is `Vec<Vec<Box<[f32]>>>`
  indexed `[mesh node][sink][edge]`, built once in `for_genome`
  (`runtime/state.rs`) from `CgpGraphBackendDef::sink_weight_rows`
  (`genome/cgp/container.rs`), each entry `edge_weight(edge, sink.kind,
  input_refs)` in edge order; a VM node's entry is empty. The effects pass
  (`runtime/cgp/effects.rs`, `apply_cgp_graph_effects`) zips
  `output_sinks()` with the row, called from `runtime/cgp/execute.rs`.
- Rule after: `sink_weights[node]` is one `Box<[f32]>` per mesh node holding
  the same values in catalog-sink then edge order (the order of the sink
  half of `edge_sites`), empty for a VM node or a graph with no sink edge.
  The effects pass walks the catalog as today and takes each sink's slice as
  the next `inputs.len()` weights from a running offset.
- Invariants:
  1. Same bits, same order: for every sink edge, the table entry equals
     `edge_weight` of that edge bit for bit; the debug assertion that checks
     this on every visit is kept, and a second one checks that the offset
     ends at the table's length.
  2. The table is built once at construction from the genome and is never
     edited; `for_genome` stays the only constructor.
  3. Nothing a run produces changes: the `legacy_default_short_run_identity`
     hash (`crates/v3-core/tests/baseline_worlds.rs`), the census pins
     (`crates/v3-cli/src/bench/census_pins.rs`), the tick-trace tests and
     `crates/v3-core/tests/reproducibility.rs` hold without a re-pin; the
     tracer still receives one `on_sink` per catalog slot in catalog order.
  4. A Graph node's sink-weight storage is one descriptor plus at most one
     block of its sink edges' weights, so it no longer scales with the
     136-slot catalog (the runtime half of the track's fifth criterion; the
     genome half is T33.F03's).

## Architecture

Owners against [`docs/architecture.md`](../../architecture.md): runtime
(section 3 row 7, "brain execution, its state") owns the table and the
effects pass; the genome owns the weight resolver (`edge_weight`) and the
row lengths (`OutputSink::inputs`), and runtime reuses both, so the table
stores no second copy of the row lengths (no offset array). The genome's
`sink_weight_rows` becomes the resolver that returns the flat table: derived
data computed from the genome and stored only in runtime state (rule 5). The
readers (row 10) own the Graph-node and wired-sink totals the memory reading
needs; `v3-cli` (section 2, "measurements") owns the harness that holds a
goal world's population for the reading and only formats those totals. No
known debt is paid or used, no boundary changes, and `docs/architecture.md`
needs no edit.

## Telemetry

The table change alters nothing a run observes: no counter, span, record or
config value. The harness change touches `profile-ticks`'s measurement
records only:

| Signal | Kind | Source | Context carried |
| --- | --- | --- | --- |
| `measurement.started` (`profile-ticks`) | log record | the run the harness starts | `petri.seed` and `petri.config_digest` are the selected goal world's recipe seed and resolved config digest when one is selected, today's values otherwise |

The hold and its census line go to stderr only; the `measurement.ended`
body is unchanged.

## Verification Plan

**Question.** Does the flat table keep every sink weight's bits and order,
so no trajectory, pin or trace moves and no compute regression appears,
while the memory a goal world's population retains falls by at least
`(136·G − W) × 16` bytes (`G` Graph nodes, `W` wired sinks in that
population)? A moved pin or deterministic block, a severe gate cost, or a
fall below that floor shows it wrong.

| Check | Declared | Reason |
| --- | --- | --- |
| Benchmark profiles | `gate + goal` | the track's sixth criterion requires the gate and goal trajectories unchanged, which only the goal profile's deterministic comparison shows on the three goal worlds, and the gate shows the effects-pass cost. |
| Memory reading | held `profile-ticks` on each goal world at tick 2,000, instrument commit against feature head | the track's sixth criterion reads the population's retained memory at the same tick on both builds, which no profile records. |
| Slow tests (`make rust-test-slow`) | `run` | the table change moves a test site in `crates/v3-lab/src/readings/tests.rs`, and the workflow's slow-test row declares `run` for any `crates/v3-lab` change; it runs once at Close beside `make check`. |

Run `cargo test -p v3-core --test viability` first (tick-loop code
changes). No mutation gate and no lab.

## Implementation Tasks

- [x] Instrument commit, before the table change, with no simulation change:
  the readers' population census exposes the population's Graph-node and
  wired-sink totals, `structure_means().wired_sinks` derived from the same
  count (audit A3); `profile-ticks` gains a goal-world selector that runs one
  goal world's resolved config at its recipe seed as the goal profile seeds
  and ticks it, and a hold that, after the last tick and with the population
  alive, prints one stderr line with the pid, tick, population and those two
  totals and waits until stdin closes (audit A2); the selected world's seed
  and digest reach `measurement.started`. Tests pin that a selected goal
  world resolves to that case's config digest and recipe seed, and, on a
  small sized workload, that the harness run and its totals equal a plain
  `seed_simulation` + `run_tick` loop's (no test seeds a goal world).
- [x] Table change (audit A1): `sink_weights` becomes `Vec<Box<[f32]>>`;
  the genome resolver returns the flat table; the effects pass takes each
  sink's slice by a running offset; both debug assertions (invariant 1).
- [x] Tests: a property test over random wirings (bundle members included)
  that the flat table equals the concatenation, in catalog order, of
  `edge_weight` over each sink's edges, bit for bit; a unit test that a
  Graph node's table holds exactly its sink-edge count and a VM node's
  none; the existing test sites move to the flat table.

## Verification

- [x] `cargo test -p v3-core --test viability` -> passed before the gate.
- [x] Focused tests (the property and unit tests, the moved test sites, the
      harness tests) -> passed, with the identity hash, census pins,
      tick-trace tests and reproducibility unchanged and not re-pinned;
      commands and results in
      [`docs/progress/readings/t33-f02.md`](../../progress/readings/t33-f02.md).
- [x] `make check` -> exit 0 at tested commit `39d32c198` (rebased onto main
      `5d303a055`).
- [x] `make rust-test-slow` on the final code, at Close beside `make check` -> exit 0
      at `39d32c198`.
- [x] Gate and goal summaries stored at `docs/progress/features/t33-f02.json`
      and `t33-f02-goal.json`, local raw hash/byte count and verification
      time checked, series entries point to them, no new full report staged.
- [x] Memory reading per goal world at both commits (residency unmet; user
      accepted the bytes-in-use reading, see the Exception note): `heap -s <pid>` total
      bytes in use, `vmmap --summary <pid>` malloc resident and swapped
      sizes, `ps -o rss= -p <pid>`, and the harness census line, in
      [`docs/progress/readings/t33-f02.md`](../../progress/readings/t33-f02.md).
      Retake at the rebased instrument commit (`da8af4e79`) and the head:
      one held process at a time, no other measurement, build or test
      process running on the host from any session, `vmmap --summary` read
      first as soon as the hold line appears, and `sysctl vm.swapusage`
      recorded beside each reading. If any process still shows swapped or
      compressed malloc pages, the residency condition is unmet and goes to
      the user.

## Performance and Goal Impact

**Predeclaration — written before the run.** No natural analog: a storage
change with no rule change. Gate and goal run against the epoch baselines;
every deterministic block is identical to the baseline's (any difference is
a defect, not a re-pin), every indicator is predeclared unchanged, and no
compute regression is expected: the effects pass does the same work with one
fewer indirection per sink, and `for_genome` makes one allocation per Graph
node instead of one row buffer plus one per wired sink. No epoch re-pin.

Memory: on each goal world (Orchards seed 11, Canyon seed 22, Confluence
seed 33) at tick 2,000, held by the harness on the same host at the
instrument commit and at the feature head, the population and both census
totals are identical, and the population equals that world's
`final_population` in the feature's goal summary. Both processes then hold identical deterministic
simulation state (world, logs, statistics and population) apart from the
changed storage representation and the wall-clock phase timings, so the
difference of their malloc
bytes in use is the memory the population's representation retains, and it
is resident when `vmmap --summary` reports no swapped or compressed malloc
pages in either process (a reading with any is retaken with more free host
memory). That difference is at least `(136·G − W) × 16` bytes, the track's
floor; the expected fall is about
`G × 2,176` bytes plus the per-sink blocks the flat table merges (the
epoch goal summary, `t27-f02-goal.json`, has 1.9k–6.6k creatures with
2.1–2.3 mesh nodes each, so at most about 9 MB on Canyon to 30 MB on
Orchards when every mesh node is a Graph node).
Process RSS and the malloc regions' resident size are reported beside it
with no bound: they also count freed pages the allocator keeps and the world
grids, and the parent reading on these populations, not the live world's
51%, sets any later ratio.

**Measured verdict.** Gate (`make bench PROFILE=gate FEATURE=t33-f02`, exit 0) and goal
(`make bench PROFILE=goal FEATURE=t33-f02`, exit 0) ran at the feature head against the
`t27-f02` epoch baselines: `severe` false on both, no counter flagged, every deterministic
block identical (all nine counters and every goal-world reading delta 0.000000%, digests equal,
no re-pin). Memory at tick 2,000, instrument `4d944a4bf` against head: population 6,597 / 1,938 /
3,892 equals the goal summary's `final_population` and both census totals are identical on both
builds; malloc bytes in use fall by 49,162,528 (Orchards, floor 38,099,936), 17,886,096 (Canyon,
floor 13,785,696) and 30,428,688 (Confluence, floor 23,620,864): all three clear the floor.
Residency not established: `vmmap --summary` showed swapped malloc pages in every process in
both attempts and again in the predeclared retake at the rebased instrument `da8af4e79` and head
`3e6a3ce56` (all six processes, host swap 3.4 to 3.7 GB of 4 GB used); heap bytes in use were
identical across all three readings (floor holds: differences 49,162,528 / 17,886,096 /
30,428,688) and RSS swung by hundreds of MB on identical state. The user accepted the
bytes-in-use reading with residency unmet (Exception note). Details in the readings file
(Retake 3).

- Summaries of the declared profiles: [gate](../../progress/features/t33-f02.json),
  [goal](../../progress/features/t33-f02-goal.json).
- Full readings: [`docs/progress/readings/t33-f02.md`](../../progress/readings/t33-f02.md).

## Success Criteria

- [x] A Graph node's runtime sink weights are one contiguous table in
      catalog-sink then edge order, bit-identical to `edge_weight` per edge,
      and the effects pass reads them by offset in the same order.
- [x] No genome, wire, `Debug`, mutation, trace, config or default change;
      the identity hash, census pins, tick-trace tests and reproducibility
      hold without a re-pin, and the gate and goal deterministic blocks equal
      the epoch baselines'.
- [x] On each goal world at tick 2,000 (residency condition waived by the
      user, Exception note) the resident memory the population
      retains, read as the difference of malloc bytes in use between the
      instrument commit and the feature head holding identical deterministic
      simulation state apart from the storage representation, with no malloc
      page swapped or compressed, falls by at
      least `(136·G − W) × 16` bytes, with process RSS reported beside it.

## Notes for AI Agents

- Decision: preparatory refactor A1 (readings audit): the dense 136-row
  runtime weight table becomes one flat table per mesh node; Implementation
  Task 2.
- Decision: preparatory refactor A2: `profile-ticks` gains the goal-world
  selector and the hold the memory reading needs; Implementation Task 1.
- Decision: preparatory refactor A3: the readers' census exposes Graph-node
  and wired-sink totals, the wired-sink mean derived from the same count;
  Implementation Task 1.
- Exception: the goal summary `t33-f02-goal.json` records `dirty: true`;
  the code was the feature head and the only uncommitted path was the gate
  summary `docs/progress/features/t33-f02.json`, which the readings file
  records. Its deterministic blocks equal the epoch baseline's, so a clean
  rerun could not change the verdict (spec owner ruling, 2026-11-04).
- Exception: the memory residency condition (no swapped or compressed
  malloc pages) failed in all three attempts because other applications held
  the host at 3.4–3.7 GB of 4 GB swap; the user accepted the bytes-in-use
  reading, identical across attempts and about 29% above the floor on every
  world, as meeting the criterion (user decision, 2026-11-04).
- Decision: the measurements stopped the user's live `v3-server` with the
  user's approval (2026-11-04), since `bench-wait` blocks on it.
- Deferred: review findings: correctness lens one P1 (Verification Plan
  skipped the slow tier despite a `crates/v3-lab` test-site change), fixed by
  declaring and running `make rust-test-slow`; design and code-health lenses
  none. Not a review finding: `goal_world_configs()` resolves all three
  recipes per `Options` call, startup cost only, left for T33.F03 to revisit.
- Cost: implementer 2 passes (advisor consults 2 + 2, Opus advisor); spec
  owner resumes after Plan 4; Codex challenge 2 rounds, final `ready`; Codex
  final review lens1 1 P1, lens2 0, lens3 0; benchmark specialist 3
  launches; `/usage` totals not collected in this run.
