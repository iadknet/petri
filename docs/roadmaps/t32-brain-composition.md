# T32 — Brain Composition

**Status**: Planned
**Last updated**: 2026-11-01
**Master**: [Program Roadmap](../roadmap.md)

## Goal

What one part of a creature's brain writes is added to what other parts
already wrote, as a neuron's inputs sum on its membrane, so a later node
refines an earlier node's result instead of erasing it, and a memory slot
fades at a pace each lineage evolves rather than one the world fixes.
Evidence and decisions:
[additive sink writes note](../strategy/additive-sink-writes-research-2026-11-01.md);
review: [T32 design review](../progress/readings/t32-design-review.md).

## Track Success Criteria

- [ ] Every bus write, graph `CustomOutput` sink and VM `WriteInternalPayload` alike, adds its value to the slot on every dispatch, a revisit included, and the result is sanitized (`sanitize_f32` on the sum, in both backends), so the slot a node reads is the sanitized sum of every write made to it so far this tick; the founder is rebuilt for the rule and still passes the viability gate.
- [ ] Every shared-memory write, graph `WriteSlot` sink and VM `StoreSlot` and `StoreSlotImm` alike, adds to the slot on every dispatch with the sum sanitized as on the bus, and each slot keeps a heritable fraction of its value across a tick boundary, reachable anywhere in `[0, 1]` by mutation; the world-level `shared_memory_decay_rate` is gone.

## Executable Features

- [ ] **T32.F01 — Brain Signals Add Up** — Depends on: T30.F17, T30.F19
  - Goal: Dendritic summation: a node's output adds to what earlier nodes put on the bus, so two nodes that each see part of a situation combine on one slot and a later node refines an earlier one instead of overwriting it.
- [ ] **T32.F02 — Memories Fade at an Evolved Pace** — Depends on: T32.F01
  - Goal: A leaky membrane: a memory slot adds what the brain writes to what it still holds and fades between ticks at a rate each lineage inherits and mutates, from a scratch value gone next tick to a running total that never fades.

## Notes for AI Agents

- Decisions (user, 2026-11-01): sink writes modify their target rather
  than replace it ("I *always* intended that the values being written to
  the sinks would modify the sink's value"); the operation is plain add;
  memory retention is evolvable ("It feels like that should be evolvable");
  the rows form a new track rather than reopening T25 (multiple choice,
  the assistant's recommended option); after the design review, every
  write adds, a revisit included (multiple choice "Add every time", over
  the assistant's recommended latest-write-per-node rule and a per-pass
  reset). Assistant proposals: the split into two rows and founder
  retention 0.
- What "add every time" means (user decision 2026-11-01, design review
  F1): the bus stays zeroed at tick start and carried across passes (user
  decision 2026-09-21, T19.F04 invariant 7), and every dispatch adds its
  writes to it. A node that runs on each of a tick's passes adds each
  time, so a slot grows with the pass count (about 2.7 passes per tick in
  the T30.F17 gate readings) and with laps of a cycle, bounded by the
  per-pass hop cap and priced by the hop ramp. A node counts natively: a
  `+1` write is a visit counter. A node that wants a fixed level reads the
  slot and writes the difference. The rejected latest-write rule kept
  magnitudes independent of the pass count but made a revisit change the
  slot by the difference between its new and old write, so read-and-correct
  arithmetic broke (review F1).
- The founder must be rebuilt: its node 0 writes `CustomOutput(0..5)` on
  every pass (`creature/cgp_founder.rs`), so under the rule node 1 reads
  those slots doubled on pass 2 and tripled on pass 3, against vote bars
  that are absolute. How the founder keeps a pass-independent decision
  (node 0 writing each slot's difference from what it reads, node 1
  reading differently, or another construction) is the spec's call; the
  spec predeclares the founder's behavior change and runs the viability
  gate first.
- Both backends: graph sinks write in `runtime/cgp/effects.rs`; a VM
  dispatch starts from a copy of the bus and of memory and overwrites
  entries (`WriteInternalPayload`, `StoreSlot`, `StoreSlotImm` and
  `ClearSlot` in `runtime/vm.rs`, committed by `commit_slots!` and the
  dispatch result).
  Each write instruction adds to the working copy instead of replacing the
  entry, the way `AddVote` sums into a dispatch-local vote contribution
  today; a dispatch that ends by energy exhaustion still commits nothing.
  Whether a VM read sees its own dispatch's earlier writes is the spec's
  call.
- Memory decay already exists as a world constant: `advance_shared_memory`
  (`simulation/tick.rs`) snapshots `prev_shared_memory`, then multiplies
  every slot by `1 − shared_memory_decay_rate` (production default 0.0, so
  memory never fades today). F02 replaces that constant with a heritable
  per-slot retention in `[0, 1]` beside the heritable memory mask
  (`MemoryUptake` in `genome/body.rs`, T29.F03), and retires the config field and its threading through
  `neighborhood/` (battery, drift, census, births, mutation effects,
  population sample, input use). Retention `1 − decay`; the snapshot stays
  before the fade, so `prev_shared_memory` still reads last tick's value.
- Sanitizing the sum (design review round 2, F1): today both backends
  sanitize the value before assigning it, so nothing bounds an accumulated
  target; `sanitize_f32` applies to the sum, which keeps graph sources
  (which read the stored value) and VM `LoadSlot` (which sanitizes on read)
  equal.
- Founder retention 0 (assistant proposal; the user's next turn was
  "draft the spec", with no separate confirmation): the founder writes no memory, so the
  value is neutral at tick 0 and sets what the first memory-writing mutant
  gets: a scratch slot, still readable one tick later through
  `prev_shared_memory`. Today's effective retention is 1, which under add
  with a writer every tick grows until the sanitized sum clamps at 1e9; a
  mutant must evolve retention up to hold a value. The spec owner confirms
  or changes this from F01's readings.
- Retention's mutation law must reach every value in `[0, 1]` from the
  founder, both endpoints included (design review F2). Neither existing law
  does as is: body scalars mutate multiplicatively,
  `(value × exp(delta)).clamp(min, max)` (`genome/body.rs`), so a founder
  at 0 never moves; edge retention mutates its deficit `1 − ρ` and reaches
  exactly 1 only through a separate disable operator. The spec chooses the
  law (an additive step clamped to `[0, 1]` is one) and names what it
  reuses.
- `ClearSlot` keeps its meaning: it sets the slot to zero and later writes
  add to zero. Where a graph node has both a `ClearSlot` and a `WriteSlot`
  sink on one slot, which applies first is the spec's call.
- Energy: neither row adds a capacity. Bus writes and memory persistence
  exist and are free today; retention below 1 removes value, never adds it.
  The retention gene costs as a body gene. No applied cost is added
  (assistant proposal for the design review to check against the energy
  rule).
- Unchanged by this track, with the reasons in the note: votes (already
  summed across nodes; revisit replacement is the 2026-09-20 review's
  adversarially tested rule), action parameters (`EatFoodType` is
  categorical and no input reads the surface), router gates (fresh per
  visit, nothing to accumulate).
