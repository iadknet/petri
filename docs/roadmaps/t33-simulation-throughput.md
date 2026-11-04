# T33 — Simulation Throughput

**Status**: Planned
**Last updated**: 2026-11-03
**Master**: [Program Roadmap](../roadmap.md)

## Goal

The world runs by the same rules in less wall-clock time: each row removes
work the tick does for no ecological effect, keeps every world rule, default
and config field, and keeps seeded runs byte-identical across processes and
thread counts. Program 2's successor to the archived
[T24](../archive/program-1/roadmaps/t24-simulation-throughput.md). Evidence,
options and ranking:
[food growth performance note](../strategy/food-growth-performance-research-2026-11-03.md);
review: [T33 design review](../progress/readings/t33-design-review.md).

## Track Success Criteria

- [ ] Recovery attempts are drawn over a food type's passable fertile cells only: the number landing there is one binomial draw of today's attempt count, each then picks a fertile cell uniformly with repeats allowed, so every fertile cell keeps today's chance of new growth and no tick pays for attempts on barren ground or barriers.
- [ ] The eligible set is defined by the same resolved habitat-fertility rule recovery applies today (every passable cell while fertility is disabled; otherwise the cells whose annealed fertility is above zero) and follows every change to what it depends on: the fertility toggle, fertility reseeding, the annealed fertility range, a catalog change and a barrier edit by a creature or the paint tool, each with a test.
- [ ] On `experiments/worlds/blobs-and-fruit-substrate.json` (Fruit recovers at rate 1.0 onto 6% of passable cells) the food-growth phase per tick at 8 threads is at most 0.7× the parent build's on the same host, by the T24.F02 interleaved-pair method.
- [ ] Seeded runs stay byte-identical across processes and thread counts; `crates/v3-core/tests/reproducibility.rs`, whose third type already recovers from empty, also covers a sparse eligible set.
- [ ] No world rule, default or config field changes; a trajectory moves only on a tick where a type sits below its recovery floor. Whether the three goal worlds, the gate profile and the pinned test fixtures reach such a tick is read from the parent build over each complete profile before the trajectories are predeclared (the note's census is a snapshot, not that proof), and each that does is predeclared and re-pinned under the epoch rule.

## Executable Features

- [ ] **T33.F01 — Recovery Spawns Over Fertile Ground** — Depends on: None
  - Goal: Seed rain over a landscape: a food type below its floor still receives the same chance of new growth on every fertile cell, while the seeds that would fall on rock or barren ground are no longer drawn at all, so a world with sparse fertile patches and an always-recovering food type spends a fraction of today's time growing food.

## Notes for AI Agents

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
