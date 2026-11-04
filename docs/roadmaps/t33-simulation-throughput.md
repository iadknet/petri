# T33 — Simulation Throughput

**Status**: In Progress
**Last updated**: 2026-11-04
**Master**: [Program Roadmap](../roadmap.md)

## Goal

The world runs by the same rules in less wall-clock time: each row removes
work the tick does for no ecological effect, keeps every world rule, default
and config field, and keeps seeded runs byte-identical across processes and
thread counts. Program 2's successor to the archived
[T24](../archive/program-1/roadmaps/t24-simulation-throughput.md). Evidence,
options and ranking:
[food growth performance note](../strategy/food-growth-performance-research-2026-11-03.md)
and [creature memory note](../strategy/creature-memory-research-2026-11-04.md);
reviews: [T33 design review](../progress/readings/t33-design-review.md),
[T33.F02/F03 design review](../progress/readings/t33-f02-f03-design-review.md).
The same bar covers memory: a row may also remove retained bytes a creature
holds for no ecological effect, by the same rules.

## Track Success Criteria

- [ ] Recovery attempts are drawn over a food type's passable fertile cells only: the number landing there is one binomial draw of today's attempt count, each then picks a fertile cell uniformly with repeats allowed, so every fertile cell keeps today's chance of new growth and no tick pays for attempts on barren ground or barriers.
- [ ] The eligible set is defined by the same resolved habitat-fertility rule recovery applies today (every passable cell while fertility is disabled; otherwise the cells whose annealed fertility is above zero) and follows every change to what it depends on: the fertility toggle, fertility reseeding, the annealed fertility range, a catalog change and a barrier edit by a creature or the paint tool, each with a test.
- [ ] On `experiments/worlds/blobs-and-fruit-substrate.json` (Fruit recovers at rate 1.0 onto 6% of passable cells) the food-growth phase per tick at 8 threads is at most 0.7× the parent build's on the same host, by the T24.F02 interleaved-pair method.
- [ ] Seeded runs stay byte-identical across processes and thread counts; `crates/v3-core/tests/reproducibility.rs`, whose third type already recovers from empty, also covers a sparse eligible set.
- [ ] A Graph node's retained storage no longer scales with the 136-slot sink catalog: an unwired sink costs at most one index entry in the genome and nothing in the runtime weight table, while `sink(kind)` stays total, iteration stays in catalog order, the JSON wire still carries the whole catalog, `pick_random_surface` still draws over every catalog sink, and the `Debug` text of a genome is unchanged.
- [ ] On an evolved population (the goal profile's final population of each goal world, read at the same tick on the parent and the feature build on the same host) the resident memory the population retains falls by the saving the parent's census of wired sinks implies: per Graph node with `w` wired sinks, `136 − w` weight descriptors of 16 B after F02, and `136 − w` sink records of 32 B less the index table after F03 (a fully wired node saves only F02's share), process resident memory is reported beside it, and the gate and goal trajectories are unchanged. The ratio bound, if the spec wants one, is set from the parent reading on those populations, not from the live world's 51%.
- [ ] No world rule, default or config field changes; a trajectory moves only on a tick where a type sits below its recovery floor. Whether the three goal worlds, the gate profile and the pinned test fixtures reach such a tick is read from the parent build over each complete profile before the trajectories are predeclared (the note's census is a snapshot, not that proof), and each that does is predeclared and re-pinned under the epoch rule.

## Executable Features

- [ ] **T33.F01 — Recovery Spawns Over Fertile Ground** — Depends on: None
  - Goal: Seed rain over a landscape: a food type below its floor still receives the same chance of new growth on every fertile cell, while the seeds that would fall on rock or barren ground are no longer drawn at all, so a world with sparse fertile patches and an always-recovering food type spends a fraction of today's time growing food.
- [x] **T33.F02 — Flat Sink Weight Table** — Depends on: None
  - Goal: One row of weights per brain node: the runtime keeps every sink edge's genomic weight in one contiguous table per Graph node instead of a 136-entry row of boxed slices, so a creature stops paying for 132 empty weight rows per node, the effects pass reads the same bits in the same order, and nothing about the genome, the wire or mutation changes.
- [ ] **T33.F03 — Sparse Sink Storage Behind the Whole Catalog** — Depends on: T33.F02
  - Goal: A node stores only the sinks it wires: the 136-slot catalog stays the logical surface every reader, sampler, serializer and trace sees, while the genome holds a compact list of wired sink records and an index table, so a Graph node's storage follows its wiring instead of the catalog, and the effects pass visits wired sinks only.

## Notes for AI Agents

- F02 and F03 (user, 2026-11-04). After an 18-hour live run reached 14 GB
  resident at 36,487 creatures and mean genome size 732, the user asked
  whether it was a leak, then, told it was the retained representation:
  "The genome size and population size are what I would consider normal...
  in fact I would expect both of those to be significantly larger in future
  simulations. Is there some way we can store things more efficiently and/or
  use memory more efficiently without compromising functionality and
  performance?" The
  [creature memory note](../strategy/creature-memory-research-2026-11-04.md)
  measured the paused process: 54% of the 13.36 GB heap is the fixed sink
  catalog on every Graph node (`OutputSinks`, 136 × 32 B) and its runtime
  mirror (`GraphRuntimeState::sink_weights`, 136 × 16 B descriptors), with
  3.4 of 136 slots wired per node. The user asked for an independent Codex
  analysis, which reached the same attribution and ranked the same two
  changes first, runtime table before genome storage; the user then said
  "Draft it now". Splitting into two rows, F02 before F03, and the F03
  dependency on F02 follow Codex's ranking and are assistant proposals.
- F02 rule today (`GraphRuntimeState::for_genome`,
  `crates/v3-core/src/runtime/state.rs`; `sink_weight_rows`,
  `crates/v3-core/src/genome/cgp/container.rs`): `sink_weights[node]` is a
  `Vec<Box<[f32]>>` with one entry per catalog sink, each the sink's edge
  weights by `edge_weight` in edge order; the effects pass
  (`crates/v3-core/src/runtime/cgp/effects.rs`) zips the catalog with that
  row. Rule after F02: `sink_weights[node]` is one `Box<[f32]>` holding the
  same values in catalog-sink then edge order; the effects pass takes each
  sink's slice by `inputs.len()` as it walks the catalog. Same bits, same
  order, same debug assertion against `edge_weight`. No genome, wire,
  mutation or trace change; no config field.
- F03 rule today: `OutputSinks` is a `Vec<OutputSink>` of exactly
  `FIXED_SINK_COUNT` (136) entries in catalog order, validated on
  deserialization (T30.F12); `sink(kind)` indexes by `catalog_index`;
  `edge_sites` yields the canonical edge order over compute nodes then
  sinks; `pick_random_surface` (`crates/v3-core/src/mutation/graph/operators.rs`)
  draws uniformly over `0..compute + 136`. Rule after F03: the container
  stores wired sink records (a sink with at least one edge) in catalog
  order plus a 136-entry index table; `sink(kind)` returns the stored
  record or the empty record of that kind from one shared catalog of 136
  empty records (an `OutputSink` carries its `kind`, which the server's
  brain view and the serializer read, so one sentinel for every unwired
  kind would not do); `output_sinks()` iteration still yields all 136 in
  catalog order (an unwired kind as its empty record); `edge_sites`,
  `edge_at`, `sink_surface`, `with_sink_inputs` and the `EdgeOccurrence`
  surface indices keep their values; the `read_only_list!` slice façade
  over `OutputSinks` gives way to logical reads (length, catalog-index
  lookup, catalog-order iteration) rather than a retained dense shadow; a
  `push_edge` into an unwired kind materializes its record and removing a
  sink's last edge drops it; JSON
  serialization still emits and validates the whole catalog, so the wire
  and every fixture file are unchanged; `Debug` prints the catalog view,
  so `legacy_default_short_run_identity`
  (`crates/v3-core/tests/baseline_worlds.rs`) is unchanged;
  `pick_random_surface` keeps its domain, so the mutation stream is
  unchanged. The effects pass iterates wired sinks; the tracer
  (`crates/v3-core/src/runtime/cgp/tracer.rs`) still receives its per-slot
  `on_sink` for empty slots in catalog order so tick traces are unchanged
  (the spec decides whether by a catalog-order walk under the traced path
  only). Readers that iterate `output_sinks()` or call `sink(kind)` (46
  sites in 22 files, among them `brain_units`, the drive and ring-rule
  censuses, the server's brain and genome wire views, the census pins)
  keep their results.
- Savings (note §3, inferred 30.4 Graph nodes per creature): F02 ≈ 66 KB per
  creature (18% of the live heap), F03 ≈ 120 KB (33%); the live world would
  drop from 13.4 GB to about 6.5 GB. Those figures assume the live world's
  3.4 wired sinks per node; the saving per node is `136 − w` records and
  descriptors, so the second criterion is computed from each measured
  population's wired-sink census, not from a fixed per-node figure (design
  review round 2, F1). That 51% is one mature population's malloc heap; the goal worlds' final populations (6.6k, 1.9k and 3.9k at
  the latest goal summary) carry world grids and runtime infrastructure in
  their resident memory, so the second criterion is stated per Graph node
  and the parent reading on those populations sets any ratio (design
  review F2).
- Verification plan (proposal; the spec declares it): both rows are
  rule-equivalent with no stream change, so every trajectory is
  predeclared unchanged: viability first, then gate and goal with unchanged
  trajectories; the baseline identity hash, census pins and
  `TickTracePayload` fixtures unchanged, not re-pinned; a unit test per
  kept invariant (total `sink(kind)`, catalog-order iteration, full-catalog
  JSON round trip, `Debug` equality against a dense construction,
  `pick_random_surface` domain, materialize-and-drop on edge edits); a
  property test that the sparse container and a dense reference agree on
  every lookup and iteration over random wirings; memory read as resident
  bytes per creature at the goal profiles' end, parent against feature on
  the same host, as the second criterion says; F03 also re-measures the
  cognition phase on the goal worlds by the T24.F02 pair method, expecting
  no regression. No lab. No mutation gate for F02; F03 touches no
  operator logic but the spec confirms the mutation tests cover the
  sampling domain.
- Boundaries: F02 is inside runtime state (`runtime/state.rs`,
  `runtime/cgp/effects.rs`, `execute.rs`). F03 is inside the Graph
  aggregate root (`genome/cgp/container.rs`, the `OutputSinks` type and its
  serde); no reader outside it learns the storage shape, and
  `docs/architecture.md` needs no edit: the catalog stays the contracts'
  vocabulary and the container stays its owner. Candidates not taken as
  rows (note §3): compact learner records, out-of-line edge learning
  config, on-demand action logs; the user adds them when wanted.
- Origin (user, 2026-11-03): after the
  [food growth performance note](../strategy/food-growth-performance-research-2026-11-03.md)
  ranked five rule-equivalent changes, the user chose "Make R1 a feature".
  R1 is this track's F01. The other candidates (R2 pass fusion and buffer
  swap, R3 row-relative neighbour offsets, R4 activity bitmaps with a
  directional gather, R5 chunked sparse fields) are recorded in the note and
  are not rows; the user adds them when wanted.
- Evidence: the user's live world (2500², two types, Fruit
  `recovery_spawn_rate` 1.0 with shared `recovery_floor_ratio` 1.0) spent
  105–133 ms of a 249–310 ms tick in `recovery_spawns` for Fruit across six
  sampled ticks (2026-11-03), 36–45% of the whole tick; Fruit's fertile set
  there is 3.2% of all cells, so about 6 million of the 6.25 million draws
  per tick land on barren cells or barriers and stop after one random read.
  The zero-fertility skip of 2026-10-09 (`38ba9906`) removed the other
  reads; this row removes the draws.
- Rule today (`grow`, `crates/v3-core/src/kernel/ordinary_food/ecology.rs`):
  `A = round(N × rate)` attempts, each a uniform cell over all `N` cells on
  the keyed food stream, barrier attempts skipped, zero-fertility attempts
  skipped, fertile attempts applied in attempt order as clamped adds to
  `next_density`. Rule after F01: `K ~ Binomial(A, |E| / N)` drawn once per
  type per tick on the keyed stream, then `K` uniform picks in `E` applied in
  pick order exactly as the attempts are today; `E` is the type's passable
  cells whose resolved habitat fertility is above zero, by the rule
  `CellTerms::habitat_fertility` applies today: 1.0 for every cell while
  fertility is disabled or the type has no map, otherwise
  `map_fertility(raw, min, max)`. Applying the mapped formula alone to a
  disabled configuration would empty `E` and silence recovery (design
  review F1). A fertile cell whose grazing modifier is at zero stays in `E`
  and wastes its attempt as it does today. The joint distribution of useful hits over `E` is unchanged
  (multinomial thinning); the draws differ, so it is a predeclared stream
  change closed under the epoch re-pin rule.
- `E` is a per-type bitmap plus an index list, rebuilt when the fertility
  toggle changes, when fertility is reseeded, when the annealed range moves a
  cell across zero, on a catalog change, and on a barrier edit (`set_barrier`, `place_barrier`,
  `remove_barrier` in `kernel/world.rs`, used by T28.F02 digging and
  building and by the paint tool). The binomial sampler is written in-tree on
  the keyed stream; `rand` 0.8 is a dependency, `rand_distr` is not, and a
  small exact sampler is the smaller change (the spec decides the method and
  pins its property test).
- Speedup instrument: the T24.F02 pair method (`bench --profile sweep`,
  interleaved parent and feature runs under `scripts/bench-wait`, reading
  `food_growth_ms` per tick) on the substrate recipe, which is the committed
  world closest to the live one; the live config itself is read from the
  running server and is not a committed world. The 0.7× bound is
  conservative: on the substrate recipe the recovery pass was 41% of food
  growth in the note's census run, and about 94% of its attempts are wasted.
- Verification plan (proposal; the spec declares it): before predeclaring,
  read on the parent build whether any type of the three goal worlds or the
  gate sits below its floor on any tick of the complete profile (the pass
  span or a counter of recovery ticks per type; the note's census saw the
  goal worlds above their floors at tick 500 and the T27.F02 gate summary's
  final food total at 4.5–5.5% of capacity against a 1% floor, both
  snapshots, so unchanged trajectories are a forecast until that reading
  exists, design review F4); gate and goal profiles with the trajectories
  predeclared from that reading; viability first, since small fixtures with
  a type below 1% of capacity re-pin as T24.F02's did; the reproducibility
  test's recovering third type extended to a sparse eligible set; the sweep
  pairs above; no mutation gate (no mutation code is touched). No lab.
- Boundaries: the change is inside the food ecology mechanism (`grow` and
  its state); the world's barrier setters notify the food state, which owns
  `E`. No new config field, no telemetry field removed; the recovery pass
  span keeps its name.
