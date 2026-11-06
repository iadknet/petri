# V3 Sensor Spec

Reference specification for sensor and introspection input mapping in V3 mesh
execution.

Status: Active

Related references:
- `v3-creature-identity-spec.md`
- `v3-genome-spec.md`
- `v3-mesh-execution-spec.md`
- `v3-tick-orchestration-spec.md`
- `v3-vm-isa-spec.md`
- `v3-graph-backend-spec.md`
- `v3-mutation-spec.md`
- `v3-reproduction-spec.md`
- `v3-world-grid-spec.md`
- `v3-runtime-config-spec.md`

---

## 1. Unified InputReference

```rust
pub enum InputReference {
    World(WorldInputKey),
    StaticIntrospection(StaticIntrospectionKey),
    DynamicIntrospection(DynamicIntrospectionKey),
    UpstreamSlot(usize),
    ActionQueue,
    ActionVotes,
    PreviousPassVotes,
    CommitCounts,
    PreviousOutcome,
    OwnSignals,
}
```

All node backends consume the same `input_refs` vector. The mutation draw
covers 35 buckets over the 27 input keys (`v3-mutation-spec.md`).

### Compound vs Scalar Inputs

Most `InputReference` variants are **scalar**: they resolve to a single `f32`.
Compound variants resolve to multiple sub-values addressed via `sub_idx`.

Compound inputs in v3alpha1:
- `ActionQueue`
- `World(NeighborFoodRing { type_idx })` — 8 sub-values (N, NE, E, SE, S, SW, W, NW)
- `World(NeighborBarrierRing)` — 8 sub-values
- `World(NeighborOccupiedRing)` — 8 sub-values
- `World(AreaFoodSummary { type_idx })` — 7 sub-values
- `World(AreaBarrierSummary)` — 7 sub-values
- `World(AreaOccupancySummary)` — 7 sub-values
- `World(NearbyCreature)` — 72 sub-values
- `ActionVotes`, `PreviousPassVotes` — 57 sub-values (Section 3.6)
- `CommitCounts` — 7 sub-values (Section 3.6)
- `PreviousOutcome` — 4 sub-values (Section 3.7)
- `OwnSignals` — 8 sub-values (Section 3.2)

For scalar inputs, `sub_idx` is ignored (the scalar value is returned regardless).
For compound world inputs, `sub_idx` wraps via modular arithmetic
(`sub_idx % width`); the queue, the four decision-state compounds and
`OwnSignals` read `0.0` at or past their width. One rule,
`runtime::inputs::input_channel`, gives the channel a read addresses; the
brain reads by it and the input-use census counts by it (T27.F04).

---

## 2. Sensor Snapshot Boundary

World and static-introspection values are resolved during cognition from the
frozen post-Phase-0 snapshot described in `v3-tick-orchestration-spec.md`.

Conceptual runtime-facing sensor bundle:

```rust
pub struct SensorSnapshot {
    pub local: StaticInputs,
    pub perception: PerceptionSnapshot,
}
```

Boundary rules:
- `sensors/` owns snapshot assembly.
- `runtime/` reads already-frozen values only.
- no backend reads live world state directly.
- dynamic introspection, the action queue, and the in-tick decision state
  (Section 3.6) remain live runtime reads; `PreviousOutcome` is frozen.

---

## 3. Categories

### 3.1 World

Canonical conceptual world keys:

```rust
pub enum WorldInputKey {
    FoodHere { type_idx: OrdinaryFoodTypeId },
    NeighborFoodRing { type_idx: OrdinaryFoodTypeId },
    NeighborBarrierRing,
    NeighborOccupiedRing,
    AreaFoodSummary { type_idx: OrdinaryFoodTypeId },
    AreaBarrierSummary,
    AreaOccupancySummary,
    NearbyCreature,
}
```

#### Local scalar world sensors

Resolved once per acting-creature turn from the frozen local snapshot:
- `FoodHere { type_idx }`: `clamp(food_density[self_cell], 0.0, 1.0)` → `[0.0, 1.0]`
  for the selected ordinary-food type.

Typed food sensors are bound to the configured ordinary-food type catalog for
the run. Invalid typed accesses resolve softly to `0.0` rather than hard
failing the mesh.

#### Ring sensors (compound, 8 sub-values)

Ring sensors provide neighbor cell data as compound inputs with 8 sub-values,
one per direction indexed by `Direction::to_index()`:
N=0, NE=1, E=2, SE=3, S=4, SW=5, W=6, NW=7.

- `NeighborFoodRing { type_idx }[dir]`: `clamp(food_density[neighbor], 0.0, 1.0)` → `[0.0, 1.0]`
- `NeighborBarrierRing[dir]`: `1.0` if barrier, else `0.0`
- `NeighborOccupiedRing[dir]`: `1.0` if occupied by any creature, else `0.0`

World neighbor semantics (coordinate system, direction mapping, and edge-mode
resolution) are canonical in `v3-world-grid-spec.md`.

#### Extended perception world sensors

These are fixed-width compound inputs assembled from the frozen extended
perception snapshot for the acting creature.

Shared posture:
- all values are finite `f32`
- all invalid/missing compound accesses return `0.0`
- area summaries use one global `runtime.perception.vision_radius`
- visibility considers only cells visible under the contract in Section 4
- `NearbyCreature` reads the position, vitals, kinship and colour of the four
  nearest visible creatures (Section 5.4)

### 3.2 Static Introspection

Resolved once per acting-creature turn from current creature state:

```rust
pub enum StaticIntrospectionKey {
    AgeTicks,
    OwnRed,
    OwnGreen,
    OwnBlue,
    CarriedSlot0,
    CarriedSlot1,
    CarriedSlot2,
    CarriedSlot3,
}
```

Resolved value (T17.F02):
- `AgeTicks = min(age / energy.lifecycle.age_reference_ticks, 1)`, computed
  as `f32` division by the configured span; `0.0` at birth, saturating at
  `1.0` from `age_reference_ticks` on.
- `OwnRed`, `OwnGreen`, `OwnBlue` (T27.F01) =
  `creature::colour::channels_to_rgb(phenotype_channels)[c] / 255.0`, in
  `[0.0, 1.0]`: the creature's own colour, exactly what a neighbour's
  `NearbyCreature` slot reads of it in the same tick (Section 6.5). Each is
  scalar.
- `CarriedSlot0` to `CarriedSlot3` (T28.F01) = carry slot `i`'s code,
  `CarriedSlots::codes()[i]` read through `BodyView.carried_codes`: `0.0` for
  an empty slot, `1.0` for a carried bite of food, `2.0` for a carried
  barrier (T28.F02). Each is scalar; the founder wires none.

`OwnSignals` (T27.F04) is the compound self input of the held signals:
sub-value `c` is the creature's `signals[c]` (`BodyView.signals`, copied into
`StaticInputs.signals` with no normalization or clamp), `0.0` at or past
`SIGNAL_CHANNEL_COUNT` (8). Assembled at tick start like every static input,
it reads the values held after the previous tick's cognition, so channel `c`
equals what each neighbour's `NearbyCreature` field `10 + c` reads of the
creature in the same tick (Section 6.5); a write is first read the next
tick, and a newborn reads zeros. Its read class is `Introspection`; the
founder wires none.

There is no generation input: a body cannot sense its ancestor count.

The previous tick's outcome (`PreviousOutcome`, Section 3.7) is another
self-read frozen at tick start.

### 3.3 Dynamic Introspection

Resolved live during mesh evaluation:

```rust
pub enum DynamicIntrospectionKey {
    EnergyCurrent,
    EnergyConsumedThisTick,
    HopsThisTick,
}
```

Resolved values (T17.F02), both fractions of the creature's energy scale
clamped to `[0.0, 1.0]`:
- `EnergyCurrent = clamp(energy / energy_scale, 0, 1)`: the live energy. The
  VM reads its `effective` energy mid-dispatch (what it has left after the
  charges it already owes); a negative `effective` reads `0.0`.
- `EnergyConsumedThisTick = clamp(consumed / energy_scale, 0, 1)`: energy
  consumed since turn start, including the VM's owed dispatch debt.

The energy scale (T26.F02) is one per-creature denominator for every energy
read, `creature::body::energy_scale` over the genome's body chromosome: `energy.capacity.reference` for every
creature under `energy.capacity.sensor_scale = "reference"` (the default), the
creature's own capacity under `"own"`. Under `"reference"` a creature above
the reference reads `1.0` at and above the reference, and the founder's 0.16
gate opens at 32 energy at every capacity; under `"own"` it opens at
`0.16 × capacity`. The scale travels on the sensor snapshot
(`StaticInputs::energy_scale`), assembled at turn start; no runtime copy of
the default exists.

`HopsThisTick` (T19.F05) is the raw count of mesh hops dispatched this tick,
the dispatch in flight included (the counter rises before the dispatch). It
ignores `sub_idx` and shares the introspection scalars' `Swap` kind.

### 3.4 Upstream Output

`UpstreamSlot(slot)` reads routing-parent output slots.
If `slot >= 12`, value is `0.0`.

### 3.5 Action Queue (Compound)

`ActionQueue` exposes queue contents via two-level indexing:
- `sub_idx / 3` = queue slot
- `sub_idx % 3`: `0` = action_type, `1` = param0, `2` = param1

Total sub-values: a constant `12`, four slots of three
(`mutation::compound::ACTION_QUEUE_INPUT_SLOTS`, T19.F06), whatever
`runtime.max_actions_per_turn` is. A slot past the queue's end reads `0.0`.

### 3.6 Decision State (Compound, T19.F05)

Corollary discharge: the mesh reads what it has decided so far this tick.
All three resolve live at every read (read class `decision`); a new tick
starts from zeros.

| Reference | Width | Sub-value `i` | Value |
| --- | --- | --- | --- |
| `ActionVotes` | 57 | `VoteSink::from_index(i)` | The current pass's vote vector: the sanitized sum of every contribution committed so far this pass. A dispatch sees its own earlier contribution this pass, never the one it is staging. |
| `PreviousPassVotes` | 57 | same | The vote vector at the previous pass's end; zeros in the tick's first pass. |
| `CommitCounts` | 7 | `VoteKind` index (Eat, Move, Reproduce, StealEnergy, GiveEnergy, PickUp, Place) | The per-kind bar as a raw count: commits of that kind this tick. |

### 3.7 Previous Outcome (Compound, T19.F05)

`PreviousOutcome` is perception: the previous tick's outcome signal bank
(`v3-tick-orchestration-spec.md`, Phase 2.5), assembled into
`StaticInputs::previous_outcome` at tick start from the creature's store and
never re-read during the tick. Read class `introspection`, width 4, indexed
by `OutcomeChannel` discriminant:

| `sub_idx` | Channel | Read |
| --- | --- | --- |
| 0 | `EnergyDelta` | `clamp(delta / energy_scale, -1, 1)` |
| 1 | `ActionSuccess` | succeeded / attempted, `0` when none attempted (`NoOp` succeeds) |
| 2 | `DamageDelta` | `clamp(-damage / energy_scale, -1, 0)` |
| 3 | `OffspringSuccess` | offspring spawned, a raw count |

A newborn reads zeros until its first full tick; nothing is inherited.

---

## 4. Extended Perception Visibility Contract

Canonical config owner for radius:
- `runtime.perception.vision_radius` in `v3-runtime-config-spec.md`
- default `5`
- valid range `1..=8`

Candidate window:
- all local offsets `(dx, dy)` where `dx in [-r, r]` and `dy in [-r, r]`
- self cell `(0, 0)` is included for food calculations
- self cell is excluded for non-self occupancy and nearby-creature ranking

Opacity rules:
- barriers are visible and opaque
- food is visible and non-opaque
- creatures are visible and non-opaque

LOS posture:
- visibility is computed in local-offset space
- `v3-world-grid-spec.md` owns `resolve_offset(origin, dx, dy, edge_mode)`
- sensors own opacity, strict-corner policy, and visible-cell contribution rules
- each local ray step is resolved through `resolve_offset`
- in wrap worlds, wrapping applies per step, not only at the final target

Strict-corner rule:
- for a diagonal step `(sx, sy)`, inspect the two orthogonal side cells
  `(x + sx, y)` and `(x, y + sy)`
- if both side cells are blocking barriers, diagonal advance is blocked
- if a side cell is unresolved in bounded mode, treat it as blocking for the
  corner test

Barrier visibility rule:
- if LOS reaches a barrier cell, that barrier cell is visible and contributes to
  barrier summaries
- cells beyond it on that ray are hidden

Hidden entities contribute nothing to area summaries or the nearby-creature bank.

---

## 5. Extended Perception Compound Layout

### 5.1 `AreaFoodSummary`

`sub_value_count = 7`

`AreaFoodSummary { type_idx }` uses the same 7-field layout, but each summary
is computed for a single configured ordinary-food type.

| `sub_idx` | field |
| --- | --- |
| 0 | `total_ratio` |
| 1 | `gradient_x` |
| 2 | `gradient_y` |
| 3 | `nearest_dx` |
| 4 | `nearest_dy` |
| 5 | `nearest_dist` |
| 6 | `max_value` |

### 5.2 `AreaBarrierSummary`

`sub_value_count = 7`

| `sub_idx` | field |
| --- | --- |
| 0 | `density_ratio` |
| 1 | `blocked_adjacent_ratio` |
| 2 | `gradient_x` |
| 3 | `gradient_y` |
| 4 | `nearest_dx` |
| 5 | `nearest_dy` |
| 6 | `nearest_dist` |

### 5.3 `AreaOccupancySummary`

`sub_value_count = 7`

| `sub_idx` | field |
| --- | --- |
| 0 | `count_ratio` |
| 1 | `center_x` |
| 2 | `center_y` |
| 3 | `nearest_dx` |
| 4 | `nearest_dy` |
| 5 | `nearest_dist` |
| 6 | `crowding_ratio` |

### 5.4 `NearbyCreature`

4 ranked slots × 18 fields = `72` (T25.F05: one family where
`NearbyCreatureCore`, `NearbyCreatureVitals` and `NearbyCreatureIdentity`
stood; T27.F01: the two identity comparisons replaced by the seen colour;
T27.F02: the seen creature's eight held signals). Slot `k` field `f` is
channel `18k + f` (`nearby_idx::SLOTS`, `nearby_idx::FIELDS_PER_SLOT`);
`nearby_idx::FIELDS` names each field.

Per-slot order:
- 0 `present`
- 1 `rel_x`
- 2 `rel_y`
- 3 `dist`
- 4 `energy_ratio`
- 5 `reproduce_ready`
- 6 `kin_affinity`
- 7 `red`
- 8 `green`
- 9 `blue`
- 10–17 `signal0`..`signal7`

A slot's `DirectionPair` facts are every field but `rel_x` and `rel_y`, in
layout order: 16 facts (T27.F02).

Ranking order:
1. ascending Euclidean distance
2. ascending Chebyshev distance
3. ascending `(dy, dx)`
4. ascending `CreatureId`

Only visible non-self creatures participate.

### 5.7 Direction pairs (T25.F04)

The layouts above are declared once in `contracts::inputs` (the `food_idx`,
`barrier_idx`, `occupancy_idx` and `nearby_idx` modules, re-exported from
`sensors::perception`). Beside them,
`WorldInputKey::direction_pairs()` names each `(x, y)` offset a family senses
toward a thing and that thing's plain facts, which a `DirectionPair` edge
group reads (graph backend spec, "Direction-pair edge groups"):

| Family | Pairs `(x, y)` | Facts |
| --- | --- | --- |
| `AreaFoodSummary` (any food type) | `(gradient_x, gradient_y)` 1, 2; `(nearest_dx, nearest_dy)` 3, 4 | 0, 5, 6 |
| `AreaBarrierSummary` | 2, 3; 4, 5 | 0, 1, 6 |
| `AreaOccupancySummary` | `(center_x, center_y)` 1, 2; 3, 4 | 0, 5, 6 |
| `NearbyCreature` | slot `k`: `(rel_x, rel_y)` `10k+1`, `10k+2` | `10k`, `10k+3` to `10k+9` |

Every other key declares none. `NearbyCreature`'s four pairs partition its
layout, one pair per slot, so `WorldInputKey::slot_pairs()` is true for it
alone and a drawn pair names a whole neighbor (T25.F05). Eligibility depends on the variant only, so
every `InputRef.Swap` alternative of a pair-declaring reference declares the
same pairs.

---

## 6. Field Definitions and Normalization

Let:
- `r = runtime.perception.vision_radius as f32`
- `max_candidate_cells = (2r + 1)^2`
- `max_other_candidate_cells = max_candidate_cells - 1`
- `max_dist = sqrt(2 * r * r)`
- `dx_norm = dx as f32 / r`
- `dy_norm = dy as f32 / r`
- `dist_norm = euclidean_distance(dx, dy) / max_dist`

Area-summary denominator rule:
- density and gradient denominators use full candidate-window maxima, not
  currently visible cell count

### 6.1 Food

- `total_ratio = visible_food_sum / (max_candidate_cells * world.food.shared.max_density)`
- `gradient_x = sum(dx_norm * food_ratio) / max_candidate_cells`
- `gradient_y = sum(dy_norm * food_ratio) / max_candidate_cells`
- `max_value = max visible food ratio`
- nearest fields use the nearest visible cell with `food_ratio > 0.0`

### 6.2 Barriers

- `density_ratio = visible_barrier_count / max_candidate_cells`
- `blocked_adjacent_ratio = adjacent visible barrier count among 8 immediate neighbors / 8.0`
- gradients use barrier presence `0/1`
- nearest fields use the nearest visible barrier

### 6.3 Occupancy

- `count_ratio = visible non-self creature count / max_other_candidate_cells`
- `center_x`, `center_y` are means of normalized visible non-self offsets
- `crowding_ratio = sum(1.0 - dist_norm) / max_other_candidate_cells`
- nearest fields use the nearest visible non-self creature

### 6.4 Nearby Creature Vitals (`NearbyCreature` fields 4–5)

- `energy_ratio = clamp(target.energy / target_energy_scale, 0.0, 1.0)`, with
  the target's own energy scale (Section 3, T26.F02); `0.0` for a
  non-positive scale
- `reproduce_ready = 1.0` if
  `target.energy >= energy.lifecycle.min_reproduce_energy` and
  `target.age >= energy.lifecycle.min_reproduce_age`, else `0.0`

### 6.5 Nearby Creature Identity and Colour (`NearbyCreature` fields 6–9)

- `kin_affinity = 1.0 - (popcount(observer.kin_tag ^ target.kin_tag) / 32.0)`,
  clamped to `[0.0, 1.0]`
- `red`, `green`, `blue` =
  `creature::colour::channels_to_rgb(target.phenotype_channels)[c] / 255.0`,
  in `[0.0, 1.0]`, computed when perception is assembled: the colour the
  creature shows, not a comparison with the observer's

No field compares lineage or hidden colour genes; `lineage_id` is
observation-only telemetry.

### 6.6 Nearby Creature Signals (`NearbyCreature` fields 10–17)

- `signal{c}` = the seen creature's held `signals[c]` (`BodyView.signals`),
  verbatim: no normalization or clamp (T27.F02)
- a creature holds a channel's value from the tick its mesh output commits a
  write to it until it rewrites it; values are zero at every birth, never
  decay and are never inherited
- sensor assembly at tick `t` reads the values held after tick `t − 1`'s
  cognition, so a neighbour first reads a write at `t + 1`
- an empty slot reads all zeros

Missing/absent conventions:
- out-of-range compound `sub_idx` returns `0.0`
- missing nearby-creature slots return `0.0` for all fields
- nearest-field absence convention is `nearest_dx = 0.0`,
  `nearest_dy = 0.0`, `nearest_dist = 0.0`

This absence convention is acceptable because:
- barriers cannot occupy the observer cell
- non-self creatures cannot occupy the observer cell
- food-on-self remains disambiguated by `FoodHere { type_idx }`

---

## 7. Resolution Timing

Per acting-creature turn, canonical timing is:
1. Build frozen local and extended perception snapshots from the post-Phase-0
   world state.
2. Execute runtime mesh evaluation against those frozen snapshots.
3. Resolve dynamic introspection, the action queue, and the in-tick decision
   state live during evaluation.

Canonical phase order remains in `v3-tick-orchestration-spec.md`.

---

## 8. Soft Defaults

- Missing `input_refs` index: `0.0`
- Invalid upstream slot: `0.0`
- Compound world input out-of-bounds `sub_idx`: wraps via `sub_idx % compound_width()`
- Queue and decision-state compound at or past its width: `0.0`
- Scalar input with any `sub_idx`: returns the scalar value (sub_idx is ignored)
- Unknown/unsupported key variant at runtime boundary: `0.0`

Soft defaults are deliberate to support junk-DNA evolution without crashes.

---

## 9. Backend Access Paths and Energy Cost

- VM: `ReadInput { dst, ref_idx, sub_idx }`
- Graph: `GraphSource::InputLeaf { ref_idx, sub_idx }` (implicit edge source)

Backend posture:
- backends address the same compound layout using `(ref_idx, sub_idx)`
- Graph backend uses `GraphSource::InputLeaf { ref_idx, sub_idx }` as edge
  sources (implicit inputs, not physical nodes)
- no backend reads world state directly

Energy-cost decision for v1:
- extended perception uses the same `ReadInput` energy cost as existing world
  inputs
- there is no extra creature-energy debit for larger perception families

---

## 10. Resolution Context (ResolveCtx)

Input resolution uses a shared context containing the unified sensor snapshot:

```rust
pub struct ResolveCtx<'a> {
    pub sensors: &'a SensorSnapshot,
    pub upstream_slots: &'a [f32; 12],
    pub energy: f32,
    pub energy_consumed: f32,
    pub action_queue: &'a ActionQueue,
    pub votes: &'a VoteVector,
    pub previous_pass_votes: &'a VoteVector,
    pub commit_counts: &'a [u32; 4],
    pub mesh_hops: u32,
}
```

The graph backend copies the vote vectors, bars, and hop count once per
dispatch (nothing commits mid-dispatch); the VM borrows them per read.
This struct is shared between graph evaluation and VM execution, ensuring
consistent resolution semantics across backends.
