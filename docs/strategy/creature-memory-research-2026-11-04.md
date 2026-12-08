# Creature memory: where the bytes go and what would remove them

**Date**: 2026-11-04
**Question**: A live `v3-server` reached 14 GB resident after 18 hours with a
population and genome size the user considers normal and expects to grow.
Is it a leak, what is the memory, and how can it be stored more efficiently
without changing behavior, determinism or speed?
**Method**: local evidence only. The paused process's malloc histogram
(macOS `heap -s`), six evolved creatures fetched from
`GET /v3/simulation/creature/:id`, `size_of` of the per-creature types on
the current tree (scratch test, deleted afterwards), the telemetry stack's
population and genome-size series over the run, and the code that builds a
creature's genome and runtime state. Then one independent read-only Codex
pass (`gpt-6.1-sol`, effort `high`) given the same evidence and the code,
with no diagnosis in its brief; its report agrees with the attribution
below and is summarized in section 4. No implementation, spec, roadmap or
benchmark change.

## Summary

1. **No sign of a leak.** Heap bytes divided by population × mean genome
   size stayed near 470 over 17 hours while both factors tripled: the
   growth is the retained representation of the living population. A
   smaller growth-correlated leak is not excluded by that ratio alone.
2. **54% of the heap is empty sink slots.** Every Graph node carries the
   whole 136-slot output-sink catalog (`OutputSinks`, 136 × 32 B = 4,352 B)
   and the runtime mirrors it with a 136-entry weight-row table
   (`GraphRuntimeState::sink_weights[node]`, 136 × 16 B = 2,176 B). In the
   six sampled creatures 3.4 slots per node are wired (2.5%). The two
   largest histogram classes have matching counts, one pair per Graph node.
3. **The next tiers are an order of magnitude smaller**: learner records
   (≈52 KB per creature), 40-byte genome edges (≈24 KB), the preallocated
   500-entry action log (16 KB).
4. **The effects pass walks all 136 slots on every node visit**
   (`crates/v3-core/src/runtime/cgp/effects.rs`, the sink loop), so the
   dense catalog costs tick time as well as memory.

## 1. The live world at the end of the run

| Reading | Value |
| --- | --- |
| World | 2500², two food types, 18 h, tick 56,268 |
| Population | 36,487 |
| Mean genome size (units) | 731.6 |
| Mean mesh nodes per creature | 56.5 (six samples: 36.8 Graph, 26.2 VM; 21.7 Graph nodes reachable) |
| Resident memory | 14.1 GB (peak 15.6 GB) |
| Malloc heap | 13.36 GB in 18,193,489 live allocations, 8% fragmentation |
| Heap per creature | 366 KB |

Hourly series (telemetry stack): population 3.4k → 36.5k, mean genome size
104 → 732, heap tracked their product at 465–500 bytes per unit throughout.

## 2. Attribution

The histogram's two largest classes:

| Size class | Count | Per creature | Structure | Bytes per allocation | Total |
| --- | --- | --- | --- | --- | --- |
| ≤ 5 KB | 1,110,437 | 30.4 | `CgpGraphBackendDef.output_sinks` backing buffer: 136 × `size_of::<OutputSink>()` 32 | 4,352 | 4.83 GB (36%) |
| ≤ 2.5 KB | 1,122,995 | 30.8 | `GraphRuntimeState.sink_weights[node]`: 136 × `size_of::<Box<[f32]>>()` 16 | 2,176 | 2.44 GB (18%) |

The counts match each other to 1% and match a plausible Graph-node count
per creature beside the 56.5 mesh nodes the census reports. `OutputSink` is
a 2-byte kind plus a 24-byte `Vec` of edges, padded to 32; an unwired slot
still costs the full entry. `sink_weight_rows` (`genome/cgp/container.rs`)
emits one boxed slice per catalog sink; an empty slice allocates nothing,
but its 16-byte descriptor stays in the 136-entry row.

Per creature, from the six samples' mean lengths and the measured sizes
(payload only, before allocator rounding):

| Structure | Bytes | Derivation |
| --- | --- | --- |
| Genome sink tables | 160,299 | 36.8 Graph nodes × 136 × 32 |
| Runtime sink-weight rows | 80,149 | 36.8 × 136 × 16 |
| Edge learners (`EdgeLearner` 104 B) | 31,079 | 298.8 learners |
| Genome edges (`GraphEdge` 40 B) | 23,507 | 587.7 edges, bundle members included |
| Learner order (`(EdgeOccurrence, Dynamic)` 56 B) | 21,289 | 380.2 dynamic edges |
| Action log | 16,000 | 500 preallocated 32-byte entries; the samples hold 26–184 |
| Node records, bundles, VM programs, routes, refs, creature state | ≈ 24,000 | |
| Listed subtotal | ≈ 358,000 | against 366,139 measured |

History: the fixed catalog per node dates to the original CGP backend
(`8c8aee7e1`, 2026-03-10); T30.F12 (`da14af812`, 2026-10-29) made it
mandatory and removed partial-catalog support, which the mutation operators
and census readers now rely on.

## 3. Options, ranked by saving per creature

Every option keeps the world rules, the wire shape, seeded trajectories and
the inspector's view. Savings use the inferred 30.4 Graph nodes per creature.

| Rank | Option | Saving per creature | What it must keep |
| --- | --- | --- | --- |
| 1 | Store only wired sinks behind the whole logical catalog: a compact list of wired sink records plus a 136-entry index table; `sink(kind)` stays total and O(1), an unwired kind resolving to that kind's record in one shared catalog of 136 empty records (a record carries its kind, which readers use); iteration stays in catalog order | ≈ 120 KB (33%) | `pick_random_surface` (`mutation/graph/operators.rs`) samples `0..compute + 136` including empty sinks: that domain, the canonical edge order of `edge_sites`, the full-catalog JSON (`OutputSinks` already serializes the whole list and validates it on read), the `Debug` output `legacy_default_short_run_identity` hashes, and the tick trace's per-slot `on_sink` callback for empty slots |
| 2 | Flatten the runtime weight rows: one `Box<[f32]>` per Graph node holding every sink edge's weight in catalog-sink then edge order; the effects loop takes each sink's slice by `inputs.len()` | ≈ 66 KB (18%) | The same weight bits and order; the debug assertion that the table equals `edge_weight` of each edge; no genome, wire or mutation change |
| 3 | Compact learner records: drop the occurrence duplicated by `order[dynamic]`, narrow `dynamic` to `u32`, move `Dynamic::Fixed` terms to a side table | ≈ 10 KB (3%) | Initialization (`visited || seeded`), birth-relative retention, trace decay, reward order, inheritance identities; unreachable graphs hold initialized learners (≈55 per sample creature) that seed offspring, so their state is not disposable |
| 4 | Move the optional `Learning` out of `EdgeRole::Lone` so an edge is ≈24 B | ≈ 5–10 KB (2%) | Bit-exact configurations, mutation identity, wire shape |
| 5 | Grow the action log on demand under its 500-entry cap | ≈ 11 KB (3%) at the samples' lengths | Every retained entry and eviction order; allocation timing is now in the tick |

Options 1 and 2 together return ≈ 186 KB of 366 KB (51%), and option 1
also removes the 132 empty-slot iterations per node visit from the effects
pass. Option 2 touches runtime state only; option 1 touches the genome
container that 46 readers across 22 files reach through `output_sinks()`
and `sink(kind)`, both of which keep their meaning.

## 4. Independent read

Codex, given the histogram, the six creature payloads, the type sizes and
the repository with no diagnosis, attributed the same two classes to the
same two structures with the same per-allocation sizes, ruled out a leak
on the same grounds, and ranked the same two options first. It would do
option 2 before option 1 because it changes no genome, serialization or
mutation code, and it named the constraints in the table above that this
note had not: the mutation sampling domain, the `Debug` hash fixture and
the initialized learners in unreachable graphs. Its per-creature learner
estimate (52 KB) is larger than this note's first guess.

## 5. Open uncertainty

- The histogram has no allocation backtraces: the attribution rests on the
  matching counts and the exact per-allocation sizes, not on ownership
  proof. A `MallocStackLogging` run would settle it in one command.
- The six samples over-represent Graph nodes (36.8) against the histogram's
  inferred 30.4 per creature; savings are quoted at the inferred count.
- Realized savings depend on allocator rounding; the heap's 8%
  fragmentation suggests they will be close to the payload figures.
- The 54% share is the live world's; a goal world's resident memory also
  holds its grids and runtime infrastructure, so a process-wide ratio there
  is smaller and is read from the parent build, not derived from this run.
- The T33.F02/F03 design review (Codex) could not see the raw histogram,
  payloads or the independent report, which stay outside the repository
  under the telemetry commit rule; its findings are recorded in
  `docs/progress/readings/t33-f02-f03-design-review.md`.
