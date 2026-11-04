# Food growth compute: where the time goes and what would remove it

**Date**: 2026-11-03
**Question**: Food growth is the largest phase of a tick. Which changes would
cut its cost by a large factor while keeping the ecological rules, and where
should the storage and execution boundaries sit so that many more food types,
several barrier kinds and food/fertility/barrier interactions stay practical?
**Method**: an independent pass, started from a summary of an earlier
brainstorm but not bound by it. Local evidence first: the growth code
(`crates/v3-core/src/kernel/ordinary_food/`), the T24 track record and
readings, every goal summary since T24.F02, the live world's tick traces and
phase counters read from the running telemetry stack, and a scratch census of
cell states on six worlds (harness deleted afterwards). Then external prior art
in five technique families, read from primary sources where they were
reachable and labelled secondary where not. No implementation, spec, roadmap
or benchmark-series change. Timings taken today were read on a host at load
average 25–34 with the user's `v3-server` running; they rank passes and are
not comparable to T24.F02's quiet-host numbers.

## Summary

Three facts set the agenda.

1. **Food growth is 54–81% of a goal tick and about 75% of the live tick.**
   Goal summaries since T24.F02 put food growth at 10–49 ms per tick on
   1600² worlds (the spread is mostly host load; the share is stable). The
   live world (2500², two types) spends 181–241 ms of a 249–310 ms tick in it.
2. **In the live world the hot spot is not spread but recovery sampling.**
   Six consecutive live tick traces put `recovery_spawns` for the Fruit type at
   105–133 ms per tick, more than both `growth_spread` passes together
   (41–61 ms). Fruit has `recovery_spawn_rate` 1.0 and the shared floor is 1.0,
   so every tick draws 6.25 million uniform cells, of which only the fertile
   few per cent do anything. The zero-fertility skip of 2026-10-09 removed the
   other grid reads; the one random habitat read per attempt remains, and that
   is the 111 ms.
3. **The dense pass is compute-bound, not bandwidth-bound**, and most of its
   per-cell work is address arithmetic and reads for cells that end up
   contributing nothing. The T24 notes measured single-digit GB/s; the
   stencil literature says spatial cache blocking has little left to give on
   modern memory systems. Locality tiling, the earlier session's lead
   candidate, is therefore the weakest of the options below.

Recommendation, in order, all rule-equivalent and all deterministic across
thread counts:

| # | Change | Where it pays | Expected effect | Trajectory |
| --- | --- | --- | --- | --- |
| R1 | Recovery attempts drawn only over the eligible set (passable, fertile cells): `K ~ Binomial(A, |E|/N)` then `K` uniform picks in `E` | any type below its floor with sparse habitat; the live Fruit type | live: most of the 105–133 ms per tick (the ~200,000 attempts that land on fertile cells stay; the ~6 million wasted picks go); goal worlds: none (types sit above their floors) | moves (predeclared stream change) |
| R2 | Fold `density_total` into the claim pass, swap buffers instead of copying in `write_back`, and fold the occupied, total and inhibited counts into the passes on a type that does not recover that tick (a recovering type keeps a final-state reduction, since recovery writes after the gather) | every world, every type | 2–3 full-grid passes per type per tick removed; about 10% of the phase | bit-identical |
| R3 | Interior fast path for neighbour lookup (row-relative offsets; wrap and bounded handled per row edge) | every world | up to half of `growth_spread`, to be measured | bit-identical |
| R4 | Activity bitmaps per type (nonzero cells, grazed cells), maintained by the setters and the passes and iterated by 64-cell words; claim visits only nonzero cells, gather runs as four directional sweeps over spreaders, grazing heal visits only grazed cells | sparse and patch-confined types (Fruit: 74–76% empty chunks in Orchards and Confluence, 95% zero cells in the live world), healed grazing | proportional to the zero-cell share in the census below; nothing for dense grass | bit-identical (the four sweeps keep the N, E, S, W add order per target) |
| R5 | Chunked field storage with constant tiles (absent chunk = background value) as the structure behind the memory budget for many types and future tiled execution | many food types; large worlds | memory ∝ habitat area instead of world area | none |

Not recommended as performance work, listed in §5 for the user to weigh as
ecology: growing food every N ticks, per-chunk random ticks, and countdown
regrowth. They are rule changes with natural analogues, not optimizations.

## 1. Where the time goes

### 1.1 Goal profile, 1600², 2,000 ticks, 8 threads (summaries on main)

| Closure (date) | Orchards (seed 11) | Canyon (22) | Confluence (33) |
| --- | --- | --- | --- |
| T24.F02 (2026-10-07) | 23.0 ms, 44% of 52.7 | 11.4, 37% of 30.5 | 17.6, 39% of 45.0 |
| T28.F01 (2026-11-02) | 44.2, 66% of 67.4 | 18.3, 81% of 22.7 | 31.2, 61% of 51.0 |
| T28.F02 (2026-11-02) | 41.5, 64% of 64.7 | 18.8, 76% of 24.7 | 31.3, 63% of 49.8 |
| T29.F04 (2026-11-02) | 24.2, 54% of 44.8 | 10.2, 73% of 14.0 | 17.3, 55% of 31.3 |
| T27.F02 (2026-11-03) | 49.0, 65% of 75.5 | 19.8, 78% of 25.5 | 34.3, 67% of 51.1 |
| T27.F02 goal-long (40,000 ticks) | 36.3, 26% of 137.9 | 18.0, 28% of 63.4 | 30.4, 28% of 108.7 |

Food growth per tick (ms) and its share of the tick. The 2× swing between
T29.F04 and T27.F02 on the same code path is host load, so the range is the
reading. The share rose from about 40% to 55–80% because the creature phases
fell (creature-ticks in the goal worlds are 1.3–5× fewer after T28), not because
food got slower. Goal-long is the one profile where creature phases dominate.

### 1.2 Live world (`v3-server`, run `c0945795…`, tick ≈ 21,900, read 2026-11-03 15:35)

2500 × 2500, Wrap, two food types. Primary Food: growth 0.5, recovery rate
0.01, inhibitor 0.2. Fruit: growth 0.2, recovery rate 1.0, inhibitor 0,
200 energy per unit. Shared `recovery_floor_ratio` 1.0, so both types recover
every tick. Grazing on (factor 0.1, floor 0.01, 5,000 ticks); occupancy
depletion on. Population about 3,200. Phase counters over the last 10
minutes: food growth 378.6 s of 497 s (76%); sensor assembly 33, cognition
31, actions 29, world update 15, reward learning 11.

| Tick | tick | food_growth | depletion | grazing | spread[0] | spread[1] | recovery[0] | recovery[1] | write_back[1] | cognition |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 21902 | 270 | 218 | 19 | 5 | 20 | 41 | 2 | 115 | 3 | 12 |
| 21905 | 271 | 203 | 21 | 14 | 17 | 24 | 2 | 111 | 4 | 31 |
| 21909 | 289 | 209 | 2 | 5 | 29 | 24 | 1 | 105 | 2 | 40 |
| 21913 | 249 | 181 | 8 | 3 | 28 | 16 | 1 | 111 | 2 | 29 |
| 21917 | 310 | 241 | 11 | 17 | 28 | 24 | 2 | 119 | 22 | 30 |
| 21920 | 296 | 230 | 3 | 15 | 38 | 22 | 2 | 133 | 4 | 22 |

Milliseconds per sampled tick, from Tempo. Recovery spawns for Fruit are
49–61% of food growth and 36–45% of the whole tick. The two spread passes are
15–23% of the tick. `density_total`, `write_back` and `inhibited_count`
together are 8–30 ms per tick depending on load: three to four full passes per
type that carry no ecology.

### 1.3 Pass anatomy on a quiet host (T24.F02 readings, 1600², one type)

Phase 14.7 ms: `growth_spread` 11.3, `inhibition_sums` 0.78, `write_back`
0.77, `grazing_recovery` 0.74, `depletion_recovery` 0.55, `density_total`
0.45, `inhibited_count` 0.11. Growth and spread at 11.3 ms over 2.56 M cells on
8 threads is about 35 ns of core time per cell. The pass streams about 200 MB
per type per tick; at this host's bandwidth that is about 1 ms, so the pass is
compute-bound, as the T24 track note had already measured ("single-digit
GB/s").

### 1.4 Cell-state census (scratch harness, 500 ticks, chunk 32 × 32)

Each world was seeded and run 500 ticks (300 for the 2500² live config) on
the goal seeds, then every passable cell was classified per type; "fertile" is
the recovery-eligible set (passable and habitat fertility > 0). Chunks are
32 × 32 cells; "empty" is no nonzero density in the chunk, "quiet" adds no
spreader in the four neighbouring chunks, "healed" is no grazing modifier
below 1.0. Host load 27–77 during the runs; the counts do not depend on it.

| World (seed, ticks) | Type | Zero cells | Partial | Saturated | Spreaders | Fertile | Grazed | Barrier chunks | Empty chunks (quiet) | Healed chunks |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Plains default (11, 500) | 0 | 74.6% | 1.9% | 23.4% | 23.6% | 21.7% | 58.2% | 0 / 2,500 | 0 (0) | 0 |
| Orchards (11, 500) | 0 grass | 33.8% | 39.1% | 27.1% | 27.4% | 100% | 68.0% | 0 / 2,500 | 0 (0) | 0 |
| Orchards | 1 fruit | 81.7% | 0.0% | 18.3% | 18.3% | 18.3% | 0.0% | 0 | 1,858 (1,516) | 2,456 |
| Canyon (22, 500) | 0 | 52.2% | 28.3% | 19.5% | 20.5% | 100% | 80.5% | 570 / 2,500 | 8 (0) | 28 |
| Confluence (33, 500) | 0 grass | 40.6% | 26.3% | 33.1% | 34.0% | 100% | 84.0% | 234 / 2,500 | 2 (0) | 17 |
| Confluence | 1 fruit | 89.4% | 0.0% | 10.6% | 10.6% | 10.6% | 0.0% | 234 | 1,897 (1,649) | 2,235 |
| Live config (7, 300), 2500² | 0 primary | 80.0% | 14.0% | 6.0% | 6.1% | 22.4% | 19.6% | 831 / 6,241 | 622 (42) | 2,041 |
| Live config | 1 fruit | 94.8% | 0.0% | 5.2% | 5.2% | 5.2% | 0.0% | 831 | 986 (59) | 5,327 |
| Blobs-and-fruit substrate (1, 500) | 0 primary | 41.1% | 30.7% | 28.3% | 29.6% | 100% | 90.2% | 611 / 2,500 | 11 (0) | 12 |
| Blobs-and-fruit substrate | 1 fruit | 93.9% | 0.0% | 6.1% | 6.1% | 6.1% | 0.0% | 611 | 411 (17) | 1,809 |

Cell shares are of passable cells; chunk counts are of all chunks. The
snapshot is taken after the founders' boom and crash: four of the six runs
held 37–670 creatures at the final tick (Plains 37, Canyon 79 with a minimum
of 2), so the grass zero and grazed shares show the boom's aftermath and will
drift as regrowth and healing proceed over a 2,000-tick goal run or the live
world's 24,000 ticks. The fruit shares are stable, since nothing eats fruit in
these worlds. This tempers R4's grass gain, not R1 or the fruit figures.

What the census says:

- **Cell-level sparsity is high everywhere; chunk-level sparsity is not.**
  Grass is zero on 34–75% of cells in every world, yet no 32 × 32 chunk is
  empty: grazing and spread leave some food in every chunk. A skip at chunk
  granularity gives grass nothing.
- **Patch-confined types are the exception.** Fruit in Orchards and
  Confluence is zero on 82–89% of cells and 74–76% of its chunks are empty,
  60–66% empty with quiet neighbours; its grazing grid is healed in 89–98% of
  chunks. Fruit's growth pass and grazing pass in those worlds can skip
  three quarters of the grid exactly.
- **Fragmented habitat defeats coarse chunks.** The live config has 5,000
  fruit blobs of radius 1–5 and 6,000 primary blobs of radius 1–3: 95% of
  cells hold no fruit but only 18% of chunks are empty (plus 13% all-barrier
  chunks, which today still pay a barrier read per cell in both passes). To
  exploit this the activity structure has to be finer than 32 × 32: a per-type
  bitmap of nonzero cells, iterated by 64-cell words with empty words skipped,
  is the form that follows the habitat shape at any scale (the 8 × 8 table
  below shows 65–76% of 64-cell blocks skippable on the live config).
- **Recovery eligibility is small where it matters.** Fruit's fertile set in
  the live config is 5.2% of passable cells, 3.2% of all cells, so R1 would
  make about 200,000 picks per tick instead of 6.25 million. Grass in the goal
  worlds is fertile everywhere, so R1 changes nothing there, and those types
  sit above their floor anyway.
- **Grazing is mostly healed only for uneaten types.** Grass is grazed on
  58–84% of cells after the boom; its heal pass cannot be skipped. Fruit's
  can, almost entirely.
- **Saturated cells are common** (20–33% of grass cells) but a saturated
  cell still spreads into non-saturated neighbours, so "saturated chunk"
  skipping is only exact where the whole halo is saturated too; the census
  found 4–120 such chunks per world. Not worth a mechanism.

Pass timings on these runs (10 `grow` calls on the final state, load 27–77)
rank the same way as the live traces: `growth_spread` first for every type,
`recovery_spawns[1]` 300 ms of 593 on the live config and 49 of 120 on the
substrate recipe (rate 1.0, fertile set 6.1%), then `write_back`,
`density_total`, `grazing_recovery`, `depletion_recovery` and
`inhibition_sums` at 3–30 ms each. They are not quoted further because the
load made them 2–3× the live-trace values.

Granularity check, 8 × 8 blocks (64 cells, the size of one bitmap word):

| World | Type | Blocks | All-barrier | Empty (quiet) | Skippable share | Healed |
| --- | --- | --- | --- | --- | --- | --- |
| Live config | 0 primary | 97,969 | 25,177 | 38,264 (16,555) | 65% | 50,099 (51%) |
| Live config | 1 fruit | 97,969 | 25,177 | 49,439 (23,723) | 76% | 72,703 (74%) |
| Orchards | 0 grass | 40,000 | 0 | 14 (3) | 0% | 1,195 (3%) |
| Orchards | 1 fruit | 40,000 | 0 | 31,990 (30,742) | 80% | 39,945 (>99%) |

At 64 cells the live world's fragmented habitat becomes 65–76% skippable
(10–31% at 32 × 32), while Orchards grass stays at 0% at any block size: for
grass only a per-cell test (the nonzero bitmap in the claim pass, the
spreader sweeps in the gather) removes work. Both forms are covered by R4.

## 2. What a tick of growth does per cell, and what it need not do

The claim pass (`claim_cell`) returns early for barriers and empty cells, so
empty cells cost one density read and one barrier read. The gather pass
(`gather_cell`) does not: for every passable cell it resolves all four
neighbours (`idx % width`, `idx / width`, `Position::new`, `rem_euclid` twice,
re-linearize), dedups them, and reads four 16-byte claims to see whether any
pick is this cell. On a 1600² world that is about 10 million neighbour
resolutions per type per tick, each with several integer divisions, for cells
of which the large majority receive nothing. Row-based iteration already knows
`x` and `y`; the row above and below are two offsets per row, and only the
first and last column of a row need an edge branch. This is R3.

`density_total` makes a full pass per type to compute the recovery-floor
ratio, which is only consulted after `growth_spread`; the claim pass visits the
same rows and can carry the same row-ordered partial sums, so the pass can go
with bit-identical output. `write_back` copies `next_density` over the type's
grid and counts occupied cells and total density; swapping the two buffers
removes the copy for every type. The counts are another matter: recovery
writes into `next_density` after the gather, so gather-row partials would miss
its additions and newly occupied cells, and adding the deltas afterwards does
not reproduce the row-ordered `f32` sum. On a type that does not recover that
tick the gather's partials are the final state and replace the pass exactly;
on a recovering type the counts stay a final-state reduction (one streaming
pass over the swapped buffer, no copy). `inhibited_count` follows the same
split: the gather's row partials count the flags on a non-recovering type,
and a recovering type keeps the scan. These are R2.

Recovery sampling (`grow`, the `spawn_attempts` loop) is sequential and makes
`A = round(N × rate)` uniform picks over all `N` cells, barriers included.
Each pick reads the barrier byte and the habitat fertility at a random
address; a pick on a zero-fertility cell stops there (the 2026-10-09 skip),
a pick on a fertile cell does the full clamped add. The useful work is
proportional to `A × |E| / N`, where `E` is the set of passable fertile
cells; the wasted work is proportional to `A`. The live world has `A = N`
for Fruit, so wasted work is 6.25 million random reads per tick. R1 draws
how many attempts land in `E` as one binomial, then makes only those picks,
each uniform over `E`. The joint distribution of hits over fertile cells is
unchanged (multinomial thinning), wasted attempts remain wasted (the rate is
not inflated), and the cost becomes `O(|E| × rate)`. The eligible set is a
per-type bitmap plus an index list, rebuilt when fertility is reseeded, when
the annealed fertility range moves (eligibility is `map_fertility(raw, min,
max) > 0`, so a changing effective minimum can flip cells), or when a barrier
changes (T28.F02 digs and builds are the only runtime barrier edits),
and the new draws stay on the keyed food stream, so the result is independent
of thread count.

The gather can also be made sparse without changing a bit. Every source has
one pick, in one of four directions, so the deposits into a target row `y`
come from the spreaders of row `y − 1` that picked south, of row `y + 1` that
picked north, and of row `y` that picked east or west. Today each target
adds its sources in the fixed order N, E, S, W with a clamp after each add.
Four sweeps over the spreader bitmaps (all north deposits, then east, then
south, then west), each sweep writing to disjoint targets within a row, apply
exactly the same sequence of clamped adds to every target, so the result is
bit-identical for density while the work becomes proportional to the number
of spreaders instead of the number of cells. Two details carry over from the
T24.F02 spec: on a wrapped grid of width or height 1 or 2 one source is both
the N and the S (or E and W) neighbour of a target and is counted once today,
so the sweeps must dedup such a source rather than deliver it twice, and the
sweep direction must be recovered from the pick index, which is ambiguous
exactly on those grids; the 1 × 1, 1 × 2, 2 × 2 and 1 × N fixtures already
exist. The suppression telemetry is then accumulated sweep by sweep rather
than cell by cell, so `growth_suppressed_*` moves its last bits once. The
own term is written only for nonzero cells; the rest of `next_density` is a
streaming fill. This is R4's gather;
the census (§1.4) says it pays for every type on cells and that a coarser
chunk test does not.

A per-cell independent form (`hits ~ Binomial(A, 1/N)` per eligible cell,
one keyed draw each, fully parallel) has the same marginals and is the natural
tile-local form; its total attempt count is random rather than fixed. The two
agree to O(1/N) (Poissonization: independent Poisson counts conditioned on
their total are multinomial, §3.5). R1 keeps the fixed total because it is
also the cheaper form when habitat is sparse; the per-cell form is the right
one if recovery ever moves into a per-chunk executor (§6).

## 3. Prior art, by technique family

### 3.1 Activity-driven skipping (dirty regions, active chunks, tickable lists)

- **Noita** (Nolla Games): the world is split into 64 × 64 chunks and "each
  chunk keeps a dirty rect to indicate which pixels need to be updated"; a
  chunk marks itself when something moves inside it. Source: 80.lv write-up of
  Petri Purho's GDC 2019 talk "Exploring the Tech and Design of 'Noita'"
  (secondary; the GDC Vault page only carries the session description).
- **Factorio**: forum answers by staff describe update cost as following
  active chunks and what is in them, with inactive entities suspended
  (Friday Facts #200 is named as the design post). Secondary.
- **PaperMC** (Minecraft server fork): the "Optimise random block ticking"
  patch replaces sampling every position with a draw into a per-section
  `tickingList` of blocks that can respond, with the rationale that "the vast
  majority of attempted block ticks (~95% in my testing) fail". This is R1's
  exact shape: sample over the set that can respond, not over all positions.
  Primary (patch text).

Fit: Petri's food grid has the same structure. Empty cells, healed grazing
cells and zero-depletion cells have a fixed output; the inputs that can change
them are consumption (a setter), spread from a neighbour (a spreader in the
halo), recovery hits (known after the draw) and barrier edits (a setter).
Per-chunk counts maintained at those points give an exact activity test that
depends only on state, never on scheduling.

### 3.2 Sparse fields with constant tiles

- **OpenVDB** (Museth, SIGGRAPH/TOG 2013; current documentation): "A tile
  value is a uniform value assigned to all voxels subsumed by a given node";
  leaf nodes "hold the actual unique voxels"; "the background value is a unique
  value (stored at the root level)" returned where neither a tile nor a leaf
  resolves; `prune` "replaces with tile values any nodes that subsume voxels
  with the same values and active states". Primary (OpenVDB overview).

Fit: a food type's density is zero outside its habitat, its fertility is
zero outside its blobs, its grazing modifier is 1.0 almost everywhere, and
depletion is zero where no creature stands. A two-level grid (chunk table →
chunk payload or constant) stores each of these as payloads only where they
vary. At 1600² a dense `f32` field is 10 MB; three fields per type at 50
types is 1.5 GB dense, and a few tens of MB sparse for types confined to
patches. Rust has no established crate for this shape (`bevy_sparse_grid_2d`
is a hash-map broadphase, `sark_grids` a `BTreeMap`); it is a small, stable
piece of code and should be written in-tree.

### 3.3 Tiled parallel ownership

- **Noita** again: the multithreaded update runs "in a checker pattern of
  sorts" over four passes; in each pass every other 64 × 64 chunk is
  processed and its pixels may move within the chunk "plus 32 pixels in each
  cardinal direction", so each pixel is written by one thread without locks
  or atomics. Secondary (80.lv).
- **Rayon** gives one-dimensional `par_chunks_mut` ("Returns a parallel
  iterator over at most `chunk_size` elements of `self` at a time") and no 2D
  tiling helper; 2D tiles over one flat buffer need either row bands (what
  `grow` does today) or chunk-owned storage (§3.2), where parallel iteration
  over chunks is natural and neighbour reads cross into read-only neighbour
  chunks.

Fit: Petri's claim/gather already has the ownership property (a cell's
density is written by exactly one gather) and needs no checkerboard; the
reach is one cell, known statically. Tiling is therefore not needed for
correctness, and §3.4 says it is unlikely to pay for locality alone. It
becomes worthwhile only as the execution unit of R4/R5, where a chunk is
skipped or run as a whole.

### 3.4 Stencil cache blocking

- Datta et al., "Stencil Computation Optimization and Auto-tuning on
  State-of-the-art Multicore Architectures" (SC 2008), and the SIAM Review
  follow-up "Optimization and performance modeling of stencil computations on
  modern microprocessors" (2009): the extended paper notes that "recent trends
  in memory system organization have reduced the efficacy of traditional
  cache-blocking optimizations", and that the gains move to time skewing
  (temporal blocking across iterations), with the advice not to cut the
  unit-stride dimension. Secondary: abstracts and slide summaries; the PDFs
  were not readable from this host (TLS error).

Fit: temporal blocking needs several iterations of the same stencil between
synchronizations; Petri runs one growth step per tick between creature
phases, and the per-cell work is arithmetic-bound (§1.3). Spatial blocking
for locality is the one option in this note with literature against it.

### 3.5 Sampling

- **Poissonization**: if cell counts are independent Poisson, their joint
  distribution conditioned on the total is multinomial with probabilities
  proportional to the means; the coupling between a fixed-total multinomial
  and the Poisson-total vector differs by a multinomial of size |N − n|
  (lecture notes and the papers surfaced in the search; standard result).
  This is what lets the per-cell form of R1 claim the same marginals as
  today's fixed-total sampler.
- **Minecraft random ticks**: "some blocks are chosen at random from each
  subchunk" (16 × 16 × 16) each game tick, `random_tick_speed` 3 by default
  in Java Edition, "one block can be chosen multiple times in one chunk tick",
  and since 25w06a "all fully-loaded chunks now receive random ticks"
  (Minecraft Wiki, primary for the documented behaviour). A fixed count per
  section is the per-chunk analogue of recovery attempts; it removes the
  variance of attempts across chunks, which Petri's "fixed amounts are
  artificial" rule argues against, so a per-chunk binomial draw would be the
  Petri form if recovery ever runs per chunk.

### 3.6 Slow-timescale vegetation (ecology, not optimization)

- **NetLogo Wolf Sheep Predation**: each patch has a `countdown`; an eaten
  patch regrows when its countdown reaches zero, with `grass-regrowth-time`
  (default 30) as the regrowth delay. Secondary (EduTechWiki and the Mesa
  port, whose `GrassPatch.get_eaten` is documented as "Mark grass as eaten and
  schedule regrowth"; the NetLogo community file 404s).
- **Sugarscape** (Leicester course specification): sugar grows back
  `sugarGrowBackRate` units every `sugarGrowBackInterval` ticks. Secondary.
- **RimWorld**: three tick intervals, normal (1/60 s), rare (250 ticks) and
  long (2,000 ticks), with slow-changing things on the slower intervals.
  **Dwarf Fortress**: plant `GROWDUR` units are 100 ticks. Wiki pages,
  secondary.

These are the levers in §5. They are common in agent-based ecology because
plants change on a slower clock than animals move, which is also their natural
analogue.

## 4. Options weighed

Criteria: rule equivalence (same ecology, or a predeclared stream change
only), determinism across thread counts, size of the gain on the live and
goal workloads, implementation size, and whether the change leaves room for
many types and interacting layers.

| Option | Rule | Live gain | Goal gain | Size | Verdict |
| --- | --- | --- | --- | --- | --- |
| R1 eligible-set recovery | stream change, same distribution over fertile cells | ~110 of 270 ms per tick | none now (types above floor); large for any sparse type below its floor | small: bitmap + index list per type, one binomial draw, rebuild on barrier edit | adopt first |
| R2 pass fusion + buffer swap | bit-identical (counts folded only on non-recovering types) | ~10 ms | ~1.3 of 14.7 ms (9%) | small, local to `grow` | adopt |
| R3 interior neighbour fast path | bit-identical | part of 40–60 ms | part of 11.3 ms | small | adopt after a 1-hour measurement |
| R4 activity bitmaps, sparse claim and directional gather | density bit-identical; suppression telemetry sums move bits once (accumulated per sweep) | fruit: 95% of cells skipped in both passes; grass: 80% in claim, nothing in gather | fruit in Orchards and Confluence: 82–89% of cells; grass: 34–52% of claims only | medium: bitmaps in the setters and passes; recovery picks drawn before the gather so hit cells are visited | adopt after R1–R3; the first step that needs the §6 roles |
| R5 chunked storage, constant tiles | none | memory only | memory for many types | medium–large: `Grid<T>` behind the food state, random access becomes two-level | adopt when the type count grows; design with R4 so the chunk and the bitmap word agree |
| Locality tiling (earlier lead) | bit-identical | unmeasured; §3.4 says small | same | medium | not first; fold into R5 if ever |
| Cached neighbour tables | bit-identical | trades arithmetic for 4 × 4 B reads per cell | same | small | superseded by R3, which costs nothing |
| Per-cell Bernoulli recovery | rule change (no repeat hits) | similar to R1 | — | small | no: changes the ecology for no extra gain over R1 |
| Batched add by hit count | rounding differs from k adds | tiny | — | tiny | no |
| GPU | numerics implementation-defined | — | — | large | no (2026-10-06 assessment stands) |

Specializing out cross-type inhibition when no inhibitor is set, and tuning
rayon job sizes, are valid but small; they belong in R2's implementation
notes, not in the ranking.

## 5. Ecological levers (rule changes; the user's call, not performance work)

| Lever | Natural analogue | What changes | Cost effect |
| --- | --- | --- | --- |
| Grow every `k` ticks with `k`-step rates (Sugarscape growback interval, RimWorld rare tick) | plants on a slower clock than animals | eaten cells stay empty up to `k − 1` ticks longer; spread happens in `k`-tick pulses; every tuning in `docs/strategy` and the recipes was made at `k = 1` | ÷k on every pass |
| Stagger: 1/k of the chunks per tick (rolling update) | growth is asynchronous across a landscape | a cell's growth clock depends on its chunk; smooth in aggregate | ÷k, smoother load than pulses |
| Recovery as a per-chunk draw (Minecraft random ticks, binomial per chunk) | seed rain per area | fixed total becomes independent per chunk; same marginals (§3.5) | enables per-chunk execution of recovery; small on its own |
| Regrowth as a scheduled event per eaten cell (NetLogo countdown) | regrowth time after grazing | replaces exponential local growth with a timer; spread would need its own event | removes the per-cell growth pass; a different model of growth |
| Logistic growth with a closed form between reads | carrying capacity per cell | growth no longer unbounded until clamp; cells could be updated lazily when read | large, but every coupling (grazing, depletion, inhibition) breaks the closed form |

Petri's rules are "every mechanism needs a natural analogue" and "fixed
amounts are artificial", so a cadence change is defensible as ecology, and a
fixed count per chunk is not. None of these is needed to reach the R1–R4
gains, which is why they are separated.

## 6. Boundaries for many types and interacting layers

Three roles, named so that none grows into a framework before a second
mechanism family exists:

- **Fields** own storage: one chunked, sparse grid per layer (`density[type]`,
  `fertility[type]`, `grazing[type]`, `depletion`, barriers, and later any
  barrier property), each with a background value and per-chunk payloads only
  where values vary (§3.2). A `set` on a background chunk materializes it; a
  pass that leaves a chunk uniform may prune it. Activity bitmaps (nonzero,
  spreader, grazed, fertile) live next to the payload and are maintained by
  the setters and the passes; the census says the word (64 cells), not the
  chunk, is the granularity that follows the habitat. Random access
  (`food_at`, sensing, eating) becomes chunk index plus offset, shifts and
  masks with power-of-two chunks.
- **Mechanisms** own rules: growth, spread, inhibition, recovery, grazing
  heal, depletion, and later barrier erosion or fertility change. A mechanism
  declares what it reads, its reach in cells (one for spread today), and the
  one field it writes. Within a tick the mechanisms keep today's order and
  today's reads: depletion recovers and grazing heals before growth reads
  them, growth reads the inhibition sums of this tick's starting densities,
  and recovery adds after the gather; a universal "read last tick's value"
  rule would put a tick of lag into those reads and change the ecology, so it
  is not part of this plan. Where a future interaction has no current rule
  (food changing fertility while fertility changes food), the pair of
  mechanisms declares which one reads the other's previous-tick value, so the
  outcome never depends on which mechanism or chunk ran first; that is a
  design decision of the feature that adds the interaction.
- **Execution** owns chunks, halos, activity and scheduling: it runs each
  mechanism over the active cells (the bitmap words, or chunks for a
  mechanism whose reach makes chunks the natural unit) in row order on the
  rayon pool, reduces telemetry partials in row order, and swaps buffers. The keyed stream (tick, type, purpose, cell) stays the
  only randomness, so activity and scheduling cannot change a trajectory.

What to avoid: a universal "passable" boolean as the only barrier property
(a barrier kind that blocks creatures but not spread needs a per-cell property
record or a per-kind field, and the mechanism decides what it reads); a fixed
halo width baked into the storage (reach belongs to the mechanism); and
building the executor before R4 needs it. R2 and R3 are inside today's `grow`
and need none of this. R1 needs only the eligible bitmap. R4 is the first step
that needs activity bitmaps in the setters, and R5 is the storage that makes
the memory budget natural; they should be designed together, after R1–R3 have
landed and been measured.

Memory budget at 1600² (dense `f32` field 10.24 MB; `bool` 2.56 MB):

| Types | Dense today (density + fertility + grazing + depletion + scratch) | Chunked, habitat at 20% of the world |
| --- | --- | --- |
| 2 | 3 × 2 × 10.24 + 10.24 + 71.7 (claims 41, next 10, sums 10, flags 2.6 + barrier 2.6) ≈ 143 MB | ≈ 25 MB payloads + 72 MB scratch |
| 10 | ≈ 390 MB | ≈ 70 MB + scratch |
| 50 | ≈ 1.6 GB | ≈ 310 MB + scratch |

The live 2500² world multiplies every dense figure by 2.44. Scratch stays
dense until the gather is chunked too (R5).

## 7. Open uncertainty and the proof of concept

- R4's gain is bounded by the zero-cell share (§1.4): 82–95% for fruit types,
  34–52% for grass in the claim pass. The gather's gain on grass depends on
  the spreader share (20–34%), which the census measured, and on how much of
  `gather_cell` is the neighbour arithmetic R3 removes first; measure R3
  before sizing R4.
- R3's share of `growth_spread` is estimated from instruction counts, not
  measured. The proof is one hour: a branch that passes `(x, y)` and the
  row-above and row-below offsets into `gather_cell` and `claim_cell`, with
  the T24.F02 sweep pair method (1600², 100 ticks, seed 11, 8 threads,
  interleaved pairs) on a quiet host.
- R1's gain on the live world is read from six traces under heavy load; the
  share (over half of food growth) is robust, the absolute number is not. The
  proof is the same pair method on the live config
  (`experiments/worlds/blobs-and-fruit-substrate.json` is the closest
  committed recipe; the live config has a channels layer that widens Fruit's
  eligible set and should be measured as saved from the server).
- Binomial sampling on the keyed stream needs an in-tree sampler (`rand`
  0.8 is already a dependency; `rand_distr` is not, and a 60-line inversion
  or BTRD sampler keyed from the stream is the smaller change). The spec
  decides.
- R4's sweep-ordered telemetry reductions move the last bits of
  `growth_suppressed_*` once; the epoch re-pin rule covers it. Simulation
  state is unaffected by R2–R4; R1 is a predeclared stream change.

## Sources

Local: `crates/v3-core/src/kernel/ordinary_food/{ecology,state,stream,pass_clock,grazing}.rs`
at `2b4af73af`; `docs/progress/readings/t24-f02.md` and `t24-f03.md`;
`docs/archive/program-1/roadmaps/t24-simulation-throughput.md`; goal summaries
`docs/progress/features/{t24-f02-parallel-food-regrowth,t28-f01-carrying-and-food-caching,t28-f02-digging-and-building,t29-f04-body-mutation-rate,t27-f02}-goal.json`
and `t27-f02-goal-long.json`; the live run's Prometheus counters and Tempo
traces via the `petri-telemetry` stack; the live config from
`GET /v3/simulation/config`; the 2026-10-09 zero-fertility skip (`38ba9906`).

External (read 2026-11-03):

- 80.lv, "Noita: a Game Based on Falling Sand Simulation",
  <https://80.lv/articles/noita-a-game-based-on-falling-sand-simulation>
  (secondary account of Purho's GDC 2019 talk; session page
  <https://gdcvault.com/play/1025695/Exploring-the-Tech-and-Design>).
- PaperMC patch "Optimise random block ticking" (mirror),
  <https://ayakael.net/mirrors/papermc/src/commit/09a1be7aef57920fe82b9d2df0108bf53f99ac46/patches/server/Optimise-random-block-ticking.patch>.
- Factorio forums, staff answers on active chunks and suspended entities,
  <https://forums.factorio.com/viewtopic.php?p=298094> (secondary).
- OpenVDB documentation, overview (tiles, leaf nodes, background, prune),
  <https://www.openvdb.org/documentation/doxygen/overview.html>; Museth,
  "VDB: High-Resolution Sparse Volumes with Dynamic Topology", ACM TOG 2013.
- Rayon `ParallelSliceMut`,
  <https://docs.rs/rayon/latest/rayon/slice/trait.ParallelSliceMut.html>.
- Datta et al., SC 2008, abstract and slides,
  <https://bebop.cs.berkeley.edu/pubs/datta2008-pp-slides.pdf>; SIAM Review
  2009 version <https://bebop.cs.berkeley.edu/pubs/datta2008-stencil-sirev.pdf>
  (secondary: the PDFs did not fetch; claims from abstracts and search
  summaries).
- Minecraft Wiki, "Tick", <https://minecraft.wiki/w/Tick>.
- Poissonization: lecture notes (Helsinki categorical data analysis,
  <https://wiki.helsinki.fi/xwiki/bin/download/SocStats/Categorical%20Data%20Analysis%2C%20autumn%202015/WebHome/LAA0515.pdf?rev=16.2>)
  and the coupling in arXiv 2205.03317; standard result.
- NetLogo Wolf Sheep Predation via EduTechWiki
  <https://edutechwiki.unige.ch/en/NetLogo_Wolf_Sheep_Predation_model> and the
  Mesa port <https://mesa.readthedocs.io/latest/examples/advanced/wolf_sheep.html>
  (secondary).
- Sugarscape course specification,
  <https://courses.cs.duke.edu/compsci308/spring25/assign/02_simulation/Sugarscape_Leicester.pdf>
  (secondary).
- RimWorld wiki "Ticks" <https://rimworldwiki.com/wiki/Ticks>; Dwarf
  Fortress wiki "Time" <https://dwarffortresswiki.org/Time> (secondary).
- Rust crates checked and found not to fit: `bevy_sparse_grid_2d`
  <https://docs.rs/bevy_sparse_grid_2d>, `sark_grids`
  <https://docs.rs/sark_grids>.
