# T33.F01 — Recovery Spawns Over Fertile Ground

**Status**: In Progress
**Last updated**: 2026-11-04
**Feature**: T33.F01
**Track**: [T33 — Simulation Throughput](../../roadmaps/t33-simulation-throughput.md)

## Goal

Seed rain over a landscape: a food type below its recovery floor draws how
many of today's recovery attempts land on its passable fertile cells as one
binomial count, then places each of those on a fertile cell chosen uniformly,
so every fertile cell keeps today's chance of new growth while no tick pays
for attempts on barren ground or barriers. On
`experiments/worlds/blobs-and-fruit-substrate.json` the food-growth phase per
tick at 8 threads falls to at most 0.7× the parent build's.

## Non-Goals

- Any world rule, default or config field change; any telemetry field added
  or removed.
- The note's other candidates (R2 pass fusion, R3 row offsets, R4 activity
  bitmaps, R5 chunked fields) and per-cell or per-chunk recovery forms.
- Parallelizing the recovery pass; it stays sequential on the keyed stream.
- A reading of the live world; the substrate recipe stands in for it.

## Inputs and Invariants

Sources: the [T33 track](../../roadmaps/t33-simulation-throughput.md) F01
row, success criteria 1–4 and 7, and the Notes "Origin", "Evidence", "Rule
today", "`E` is a per-type bitmap…", "Speedup instrument", the F01
"Verification plan" proposal and "Boundaries"; the
[food growth performance note](../../strategy/food-growth-performance-research-2026-11-03.md)
§2 (the recovery rule and the multinomial thinning argument), §3.5 and §7;
the [T33 design review](../../progress/readings/t33-design-review.md). No
dependency row.

| Item | Today (`grow`, `kernel/ordinary_food/ecology.rs`) | After |
| --- | --- | --- |
| Attempt count | `A = round(N × rate)` for a type whose row-ordered density ratio is below `recovery_floor_ratio` and whose rate is above 0, `N` = all cells | unchanged |
| Eligible set `E` | none | the type's passable cells whose resolved habitat fertility is `> 0`, in ascending cell index; `#E` is its size |
| Draws | attempt `i` lands on `RecoveryCell` draw `below(i, N)`; barrier attempts skip; habitat-zero attempts return early; others apply | `K ~ Binomial(A, #E/N)` from a new purpose `RecoveryCount`; pick `j < K` lands on `E[below(j, #E)]` on `RecoveryCell` |
| Application | each applying attempt is `recovery_attempt` (clamped add to `next_density`, inhibited flag, suppression sums) in attempt order | each pick is `recovery_attempt` in pick order, unchanged |
| Cost | `O(A)` random reads | `O(K)` picks plus `O(A · min(p, 1 − p))` sampler draws, `p = #E/N`; an `O(N)` build of `E` only when a cached `E` is stale |

Resolved habitat fertility, the one rule `E` uses: `1.0` while
`fertility.enabled` is false, otherwise `map_fertility(raw, eff_min,
eff_max)` with the annealed range for the tick
(`effective_fertility_range`). Every valid type always holds a raw grid
(`OrdinaryFoodState::new` and `resize_type_storage` allocate one per type),
so the "type has no map" branch is unreachable for a valid type.

Invariants:

1. **Same law.** Under a normalized config `spawn_delta = max_density ×
   growth_rate` is finite (both are normalized finite, the rate in `[0, 1]`),
   and then an attempt outside `E` changes nothing today: a barrier
   attempt is skipped, and a cell whose resolved fertility is `≤ 0` or `NaN`
   yields a zero delta, no inhibited flag and zero suppression. So the
   ordered sequence of cells that receive an applying attempt has the same
   joint distribution before and after (a `Binomial(A, #E/N)` count of
   i.i.d. uniform cells of `E`). A fertile cell whose grazing modifier is 0
   stays in `E` and wastes its pick, as today.
2. **Identity when `E` is every cell.** When `#E = N`, `K = A` with no
   sampler draw and pick `j` is today's attempt `j`, so the run is
   byte-identical to the parent. When `#E = 0`, `K = 0` and no pick runs.
3. **`E` is a pure function of state**: the barrier grid, the type's raw
   fertility grid, `fertility.enabled` and the annealed range of the tick,
   held in ascending cell order, so it never depends on edit history, the
   thread count or the order a run reached its state.
4. **`E` follows every change it depends on**: the fertility toggle,
   fertility reseeding (`seed_fertility`, a config transition that reseeds),
   the annealed range moving, a catalog change, and every barrier write
   (`World::set_barrier`, which `place_barrier`, `remove_barrier`, terrain
   seeding, the paint tool and T28.F02's digging and building all go
   through). A cached `E` is reused only when none of these changed since it
   was built; it is built only for a type that recovers that tick.
5. **Sampler.** `K` is exact up to floating-point rounding, a pure function of
   `(key, tick, type, A, #E, N)`, in `0..=A`, and draws only from the
   `RecoveryCount` purpose, so the `RecoveryCell` picks and every other
   purpose keep their streams.
6. **Determinism.** Seeded runs stay byte-identical across processes and
   thread counts.

Sampler method. Options weighed (local code and the spec owner's recall;
the sources behind the `rand_distr` and BTRS rows were not re-read, see the
readings file):

| Option | Fit | Verdict |
| --- | --- | --- |
| `rand_distr` 0.4 `Binomial` (BTPE plus inversion) | exact; a new dependency absent from `Cargo.lock` and the local registry, an `RngCore` adapter over the keyed stream, and outputs not promised stable across its releases | no: a dependency for a small, stable piece of code |
| BTRS (Hörmann 1993) with inversion below `n·p < 10`, the form PyTorch's `sample_binomial` and TensorFlow's binomial op use | exact, `O(1)` expected draws; Stirling tail table and two code paths | no: its constant-time gain buys nothing here, since `K` picks already cost `O(K)` |
| Waiting-time inversion on `q = min(p, 1 − p)`: count geometric gaps `floor(ln U / ln_1p(−q)) + 1` (each at least 1) while their running sum stays `≤ A`, and return `A − count` when `q = 1 − p` | exact, about fifteen lines, `O(A·q) ≤ O(K)` draws | **adopt** |
| `A` Bernoulli draws | exact, `O(A)` | no: keeps the cost the row removes |

`U` is a 53-bit uniform in `(0, 1]` from each `RecoveryCount` draw; `U = 1`
gives a gap of 1. `ln` and
`exp` already run in deterministic simulation paths (`runtime/cgp/eval.rs`
sigmoid and tanh, `genome/body.rs`), so the sampler adds no new
reproducibility premise.

## Architecture

Owner: the world (`kernel`, section 3 row 3), inside the food ecology
mechanism (`kernel/ordinary_food/`). The shared rule this feature changes is
recovery sampling; its one owner is `grow` and the pass it calls, and nothing
outside `ordinary_food` applies or interprets it (the `recovery_spawns` pass
span in `pass_clock.rs` only times it). `E` reads two rules owned elsewhere
in the kernel: the resolved habitat fertility, today written three times
(`CellTerms::habitat_fertility`, ecology.rs:404; `FoodResource::effective_fertility_grid`,
mod.rs:182; `seed_density`'s fertile-candidate filter, ecology.rs:258), and
the barrier grid, owned by `World` (`kernel/world.rs`, single raw write
`set_barrier`). The feature makes the resolved habitat one resolver in
`ordinary_food` that those three sites and `E` call, and gives the barrier
grid a revision that `World` bumps in `set_barrier` whenever a write changes
a cell and hands with the grid from `WorldState::grow_food`, the only public
growth pass, to the kernel-private `FoodResource::grow`. The raw fertility
grids get a revision that `OrdinaryFoodState` bumps in `set_fertility_grid`
and `resize_type_storage`, so a reseed or a catalog change invalidates `E`
inside the food state's own operations. The food resource owns `E` and its
cache key: barrier revision, fertility revision and the habitat rule's bits
(the enabled flag and the annealed range). No known debt is paid or used, no boundary changes, and
`docs/architecture.md` needs no edit.

## Telemetry

No signal is added or removed. The `recovery_spawns` pass span keeps its
name and now times the whole recovery pass of a type: the `E` build when the
cache is stale, the count draw and the picks. No config value is added, so
no `run.started` or phase-group change.

| Signal | Kind | Source | Context carried |
| --- | --- | --- | --- |
| `recovery_spawns` (existing) | span (pass timing, T24.F03) | the recovery pass of one type below its floor | unchanged: `world.food.shared.recovery_spawn_rate`, `recovery_floor_ratio` and the per-type rates through the `food_growth` phase group |

## Verification Plan

**Question.** Does drawing recovery over `E` keep every fertile cell's chance
of growth and every run's determinism while cutting the substrate world's
food-growth time to at most 0.7× the parent's; a sampler or `E` that differs
from the rule (a goodness-of-fit, follow or identity test failing), a
trajectory that moves in a world whose parent never recovered over a sparse
`E`, or a paired median above 0.70 shows it wrong.

| Check | Declared | Reason |
| --- | --- | --- |
| Benchmark profiles | `gate + goal`, viability first (`cargo test -p v3-core --test viability`), plus the speedup pairs below | a tick-loop stream change that may move the goal worlds' trajectories and re-pin their epoch, answered by the 2,000-tick reading; the speedup criterion is a sweep pair measurement on its own world |
| Slow tests (`make rust-test-slow`) | `not run` | no `crates/v3-lab` change |

**Parent recovery reading** (track criterion 7), taken before any feature
profile runs and never retaken, by the implementer: in a scratch worktree
of the merge base, an uncommitted counter at the recovery branch of `grow`
reports per run the number of `(tick, type)` pairs that ran recovery and
whether that type's `E` at those ticks was smaller than `N`. It is read over
the complete gate profile (`make bench PROFILE=gate
FEATURE=t33-f01-parent`), the complete goal profile (`make bench
PROFILE=goal FEATURE=t33-f01-parent`), and every test `make check` runs
(`cargo test --workspace` on the instrumented build, attributed per test),
which covers the pinned fixtures (`legacy_default_short_run_identity` in
`crates/v3-core/tests/baseline_worlds.rs`, the census pins in
`crates/v3-cli/src/bench/census_pins.rs`, the viability tests). The scratch
outputs stay outside the feature worktree; only the per-run table goes to
the readings file. The parent reproduces the `t27-f02` gate and goal epoch
baselines (T33.F02's measured verdict), so those baselines are the
reference the profiles compare against.

**Speedup pairs** (track criterion 3), the T24.F02 method:

| Item | Declared |
| --- | --- |
| Builds | parent `v3-cli` from a scratch `git worktree` of the merge base outside the feature worktree (removed afterwards), feature `v3-cli` from the feature worktree, both `--release`, same toolchain |
| Workload per run | `scripts/bench-wait <v3-cli> bench --profile sweep --config experiments/worlds/blobs-and-fruit-substrate.json --width 1600 --height 1600 --founders 10000 --ticks 100 --seeds 11 --threads 8 --telemetry off --out <scratch>/<side>-<i>.json --summary-out <scratch>/<side>-<i>-summary.json`; the report's config digest must equal the recipe's (a mismatch voids the run) |
| Reading | `environment.phase_wall_clock_ms_per_seed[0].food_growth_ms` / ticks; pair ratio `r = feature / parent` |
| Pairs | 6, order alternating pair by pair, no other build, test, server or measurement running; cap 900 s of measured run time; a failed or killed run voids its pair |
| Verdict | pass: at least 4 pairs and median `r ≤ 0.70`. Near the line (median in `(0.65, 0.75]` after 6): continue alternating to 12 pairs or the cap; pass when the final median is `≤ 0.70` with at least 8 pairs. Fail: one remediation pass by the implementer, then one rerun; a second fail is a user blocker. Inconclusive (under 4 pairs, or an extension under 8 at the cap): rerun once when the host's 1-minute load has been below 10 for 60 s; a second inconclusive is a user blocker, never a waiver |

## Implementation Tasks

- [x] Parent recovery reading (Verification Plan), recorded in
      [`docs/progress/readings/t33-f01.md`](../../progress/readings/t33-f01.md)
      before any feature code is written.
- [x] One resolved-habitat resolver in `ordinary_food`, called by
      `CellTerms`, `effective_fertility_grid`, `seed_density` and `E`; the
      three existing results are byte-identical (`HabitatRule`,
      `ordinary_food/habitat.rs`).
- [x] Barrier revision in `World`, bumped by `set_barrier` when a write
      changes a cell and passed with the grid to `FoodResource::grow`; the
      raw fertility grids carry their own revision in `OrdinaryFoodState`,
      bumped by `set_fertility_grid` and `resize_type_storage`.
- [x] Recovery pass extracted from `grow` into its own function beside the
      per-type `E` cache it owns (`ecology/recovery.rs`, `FertileSets`);
      `RecoveryCount` purpose and the waiting-time sampler in `stream.rs`.
- [x] Remove `recovery_attempt`'s habitat-zero early return, unreachable once
      every pick is in `E`; the grazing-zero return stays, and
      `recovery_attempt_matches_the_full_evaluation` keeps pinning the skip
      identity for the return that remains.
- [x] Extend `food_growth_is_identical_across_thread_counts`
      (`crates/v3-core/tests/reproducibility.rs`) so its recovering third type
      recovers over an `E` smaller than its passable cells, asserted (unannealed
      sparse blobs: 5,107 of 9,099 passable cells).
- [x] Re-pin, under the epoch rule, exactly the fixtures and profiles the
      parent reading predeclares to move (Performance and Goal Impact): the
      two `mutation_on_applied_trajectory_guard_is_pinned` digests; no profile
      is predeclared to move.

## Verification

- [x] Sampler tests in `stream.rs`: `p = 0` gives 0, `p = 1` gives `A` with
      no draw, `U = 1` gives a gap of 1, `K ∈ 0..=A` (proptest), and a fixed-seed goodness-of-fit
      against the exact binomial pmf on both branches (`p < 0.5` and
      `p > 0.5`): `cargo test -p v3-core --lib ordinary_food` -> 74 passed, 0 failed.
- [x] Identity: a world with every cell eligible recovers byte-identically to
      the parent rule (reference loop in the test); pass
      (`recovery_over_an_all_fertile_world_matches_drawing_over_every_cell`).
- [x] Same law: picks land only in `E`, and over many ticks every cell of `E`
      is hit and none outside it; pass
      (`recovery_picks_land_on_the_fertile_set_by_the_count_and_cell_streams`,
      `recovery_over_many_ticks_reaches_every_fertile_cell_and_nothing_else`,
      proptest `a_fertile_set_is_the_ascending_passable_fertile_cells`).
- [x] Follow tests, one each: fertility toggle, reseed, annealed range,
      catalog change, a creature's dig or build, the paint tool; pass
      (`kernel/world/fertile_set_follow_tests.rs`,
      `a_dig_and_a_build_move_the_recovery_fertile_set_with_the_barrier`).
- [x] `cargo test -p v3-core --test viability` before the gate, then
      `cargo test -p v3-core --test reproducibility`; 30 passed, then 4 passed.
- [x] Build hygiene: `cargo test -p v3-core --no-fail-fast` (2,487 passed),
      `--features telemetry-seams --lib` (2,423 passed),
      `cargo test -p v3-cli -p v3-server -p v3-telemetry --no-fail-fast` (549
      passed: census pins and `#E = N` telemetry tests hold), `cargo fmt --all
      --check`, `make rust-clippy` and `cargo check --workspace --all-targets`
      exit 0. `make check` is not run yet.
- [x] Gate and goal summaries at `docs/progress/features/t33-f01.json` and
      `t33-f01-goal.json`; raw hashes and byte counts in the readings file;
      series entries point to them; no full report staged.
- [x] Speedup pairs: six valid pairs, median r 0.405; table in the readings file.

## Performance and Goal Impact

**Predeclaration — written before the run.** Natural analog: seed rain,
which falls on rock and barren soil as well as fertile ground, but only the
seeds that land on fertile ground can sprout; the world now draws only those.
It reaches creatures only through where and how much food a recovering type
grows, which keeps its distribution.

Trajectories, fixed by the parent recovery reading before any feature
profile runs:

| Parent reading for a world, seed or fixture | Predeclared |
| --- | --- |
| no `(tick, type)` pair ran recovery, or every one had `#E = N` | byte-identical to the parent (any difference is a defect, not a re-pin) |
| at least one pair ran recovery with `#E < N` | may move; when it moves, it is re-pinned under the epoch rule in the closing commit (gate or goal epoch baseline, or the fixture's pinned value) |

For a world predeclared to move, no indicator has an expected direction:
the run is another draw of the same process. Forecast bands against the
`t27-f02` epoch goal readings, non-blocking: final and plateau population
per goal world and gate seed within −30% to +50%; per-type
`food_density_total` at the final sample within ±30%; a miss is recorded in
the Measured verdict and does not block, and an extinction in a world that
persisted at the epoch is a world-compatibility question for the user.

Compute: no regression on any profile. In a world whose types stay above
their floors the recovery pass never runs and only the resolver refactor
touches its path. A recovering type pays one `O(N)` build of `E` per stale
cache and keeps `4 × #E` bytes of index list. Expected substrate ratio
about 0.6: the recovery pass was 41% of food growth there and about 94% of
its attempts are wasted. Threshold: the speedup verdict above; the gate's
and goal's `severe` flag as the profiles define it.

**Measured verdict.** Viability, gate and goal exit 0, `severe=false`, all
deltas 0.000000 against the `t27-f02` baselines: no re-pin, as predeclared.
Speedup: six pairs, median r 0.405, pass. Details: readings file.

- Summaries: [gate](../../progress/features/t33-f01.json),
  [goal](../../progress/features/t33-f01-goal.json).
- Full readings: [`docs/progress/readings/t33-f01.md`](../../progress/readings/t33-f01.md).

## Success Criteria

- [ ] Recovery is drawn over `E` only, by one binomial count of today's
      attempts and uniform picks with repeats (invariants 1, 2, 5).
- [ ] `E` uses the resolved-habitat rule recovery applies today and follows
      each change in invariant 4, each with a test.
- [ ] Substrate speedup pairs pass at median `r ≤ 0.70`.
- [ ] Reproducibility holds across processes and thread counts, with the
      fixture's sparse `E` asserted.
- [ ] Every trajectory matches its predeclaration; nothing re-pinned that the
      parent reading did not predeclare.

## Notes for AI Agents

- Decision: user override in the 2026-11-04 goal command, "Claude usage is low: spawn roadmap-spec-owner with model opus and effort high in place of its Fable definition, and use an Opus advisor wherever the workflow names Fable": the spec owner runs as Opus 5.5 at effort high in place of its Fable definition, and wherever the workflow names a Fable advisor an Opus advisor is used instead.
- Deferred: review finding, correctness lens P2: Codex flagged the Opus override bullet as an unrecorded premise. It stands, because the override is quoted from the user's goal command for this run.
- Decision: design-lens P1 (public `grow` needing a caller-synchronized barrier revision) is remediated: `FoodResource::grow` is `pub(in crate::kernel)`, sealed by a `compile_fail` doctest on `WorldState::grow_food`, the sole public growth pass.
