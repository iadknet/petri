# T28.F01 — Carrying and Food Caching

**Status**: Complete
**Last updated**: 2026-11-02
**Feature**: T28.F01
**Track**: [T28 — Niche Construction](../../roadmaps/t28-niche-construction.md)

## Goal

Caching and seed dispersal (scatter-hoarding jays and squirrels): a creature
picks one bite of food from a neighbouring cell into one of its four carry
slots, carries it at a movement surcharge per occupied slot, and sets it down
on another neighbouring cell, where it is eaten from the ground or grows.
`PickUp` and `Place` are directed vote kinds, each with a slot parameter;
four self inputs read each slot; every pick-up, placement and death drop is
one mechanics transaction whose stock, transfer and sink records sit in a
material ledger apart from energy; handling and load charges go through the
action cost law; slots reach the inspector, the traces and the goal readings,
which report pick-ups, placements and per-slot use in all three goal worlds,
zero included.

## Non-Goals

- Barriers: digging, building, barrier pick-up, placement and death drops,
  the food-under-a-built-barrier sink, the creature-edit publication fixture
  (T28.F02). F01 lands `place_barrier`/`remove_barrier` and tests them alone.
- Eating from a slot (user ruling, 2026-10-20); a chosen bite share or food
  type; ownership, recovery advantage or any caching reward; decay of placed
  food beyond ordinary growth and grazing; a stock ledger for growth,
  consumption or paint.
- Any change to what an eat, move, give, steal or reproduce costs or does
  beyond the load term, which is exactly 1 at zero occupied slots.
- Backward compatibility: a Graph genome serialized under the old sink
  catalog and a lab genome file under the old `GENOME_FORMAT` are rejected
  by the checks those routes already have; a plain VM genome has no catalog
  provenance and none is added; every moved pin is predeclared and re-pinned.

## Inputs and Invariants

| Input | Where | What it fixes |
| --- | --- | --- |
| Row and Notes | `t28-niche-construction.md` F01 row; Notes "Simulation mechanics owns …", "User decisions (2026-10-20)", "F01 lands `WorldState::place_barrier/remove_barrier`", "Carried food cannot be eaten", "F01 owns the live food contract", "Verification" | the transaction rule, slots, parameters, inputs, directions, the helpers, the food contract items, viability-first gate + goal |
| Design note | `docs/strategy/interaction-features-design-2026-10-20.md` §3 E, §7.2; prior-art note §5 and "Action-space design" | the shape, the failures that pay the floor, the research objections kept on record, the per-slot-use reporting |
| Archived contract | `docs/archive/program-1/specs/roadmap/t06-f01-…md` "Persistence and death contract" | exactly-once drops at the removal point; administrative removal discards |
| T28 design review | [t28-design-review.md](../../progress/readings/t28-design-review.md) F1, F3 and the qualifications | the fixture moves to F02; the `max_density` patch case; paint clears one type; `remove_creature` infers the cause |
| Dependencies | T26.F02 (`move_factor`, the body's move base), T27.F03 (`Directed` catalog shape, one arm per site, `vote-sinks.json`), T30.F06 (`resolve`/`Applied`, derived records, one removal path), T30.F20 (`input_keys!`, the one input declaration; `BUCKET_COUNT` 30, `input-use-v5`, 22 wire keys today) | the sites this feature extends |
| Code | `contracts/{votes,actions,inputs}.rs`; `runtime/action_decode.rs`; `simulation/actions/{mod,transaction,giving}.rs`; `simulation/tick/actions.rs`; `simulation/simulation.rs:77-93,113-168`; `kernel/{world,paint}.rs`; `kernel/ordinary_food/{mod,state,ecology}.rs`; `ledger/mod.rs`; `sensors/static_inputs.rs`; `creature/state.rs`; `mutation/sampling.rs`; `neighborhood/input_use/catalog.rs`; `v3-server/src/http/{creature,status}.rs`; `v3-cli/src/bench/{tracking,artifacts,census_pins}.rs`; `v3-telemetry/src/{metrics,trace,windows}.rs` | the current shapes named below |
| Readings | [t28-f01.md](../../progress/readings/t28-f01.md) | options weighed, audit A1–A8, challenge rounds |

The invariants state the closing state. Food amounts are density units.

| # | Invariant | Rule |
| --- | --- | --- |
| 1 | **Catalog** | `DirectedVoteKind::ALL` = `[Move, Reproduce, StealEnergy, GiveEnergy, PickUp, Place]` (`N` = 6): `VOTE_SINK_COUNT` 57, `VOTE_KIND_COUNT` 7, `FIXED_SINK_COUNT` 128, `ACTION_PARAM_FIELD_COUNT` 7 with `PickUpSlot` and `PlaceSlot` appended in kind-major order; `ActionType::PickUp = 6`, `Place = 7`, `ACTION_TYPE_COUNT` 8, flow keys `pick_up`, `place`; `WorldAction::PickUp { direction, slot: u8 }` and `Place { direction, slot: u8 }`, `param(1)` the slot. `decode_commit` reads `slot = round(clamp(x, 0, 3))`, non-finite → 0. No site names a kind outside the catalog's own tables, `decode_commit`, `resolve` and the commit step's record arms (T27.F03 invariant 1); the samplers draw over the new counts; `vote-sinks.json` is regenerated and pinned. `VoteKind::action_type()` maps a kind to its `ActionType` (audit A7). |
| 2 | **Slots** | `contracts::CARRY_SLOT_COUNT` = 4. `creature/carry.rs` owns `CarriedSlots` (a private `[Option<Carried>; 4]`) and `Carried::Food { type_idx: OrdinaryFoodTypeId, amount: f32 }` (F02 adds `Barrier`), with `get(i)`, `store(i, item) -> Result<(), Carried>` (fails on an occupied slot and hands the item back), `take(i)`, `occupied() -> u8`, `drain()` and `codes() -> [f32; 4]` (0 empty, 1 food, 2 barrier). The record carries `carried: CarriedSlots`, empty at every birth, never inherited, never in the genome. |
| 3 | **Pick-up** | (`simulation/actions/carrying.rs::apply_pick_up`): charge the handling effort first (`pay_effort` with base `energy.costs.handling_cost`, cause `DeathCause::ActionPickUp`, booked to `action_charges[PickUp]`); then, in this order, slot occupied → `SlotOccupied`; target off-world or a barrier → `Blocked`; the cell's densest type (highest `food_at_type`, ties to the lowest index) at or below 0 → `NoFood`; else `amount = world.consume_food_type(target, type, 0.0)` (the full bite; grazing bites as for an eat), `store(slot, Food)`, `material.food_picked_up_by_type[type] += amount`, `Success` with the amount and the type. Occupancy is not read: a cell under a creature can be picked from. |
| 4 | **Place** | (`apply_place`): the handling effort first (cause `ActionPlace`); slot empty → `SlotEmpty`; target off-world or a barrier → `Blocked`; `room = max_density − food_at_type(target, type)` at or below 0 → `NoRoom`; else `moved = world.add_food(target, type, amount)`, the applied density change; `moved` at or below 0 (`f32` absorption of a tiny amount into a dense cell) → `NoRoom` with the slot unchanged; otherwise the slot keeps `amount − moved` when positive and empties otherwise, `food_placed_by_type[type] += moved`, `Success` with `moved`. Placement changes neither grazing nor fertility; placed food grows by the ordinary rule (`ecology.rs::claim_cell`: a positive source grows by its cell's fertility) and waits where the cell is infertile. |
| 5 | **Outcomes** | `ActionOutcome` gains `SlotOccupied = 13`, `SlotEmpty = 14`, `NoRoom = 15`; `Blocked` is documented as off-world or barrier for a pick-up or place; `NoFood` is shared with eat; `succeeded()` unchanged; the wire enum and `ActionOutcome.ts` follow by the existing pin. `Applied` gains `food_type: Option<OrdinaryFoodTypeId>`, set by the two transactions on `Success`, which the action-log entry stores as `food_type` with the amount. |
| 6 | **Load** | `simulation::actions::move_effort(body, occupied: u8, energy, complexity, age)` = `energy.action_effort(energy.costs.move_cost × move_factor(body, &energy.capacity) × (1 + energy.costs.load_per_slot × occupied), complexity, age)`; `apply_move` passes `creature.carried.occupied()`, the lab passes 0. `EnergyCostsConfig` gains `handling_cost` (default 0.05) and `load_per_slot` (default 0.05), each with a `#[serde(default = "…")]` function returning its default (the `reproduce_attempt_cost` form, so an omitted field is 0.05, not 0), normalized finite and non-negative, shown by the config panel through the T30.F19 defaults projection, recorded on the `actions` phase span. |
| 7 | **World operations** | `FoodResource::add_food(pos, type, amount) -> f32` adds up to `max_density − food_at_type` and returns the applied change, the stored density after minus before (0 for an invalid type or when the addition is absorbed by rounding), so a caller never books more than the grid holds; `WorldState::add_food` returns 0 on a barrier cell and delegates otherwise. `WorldState::place_barrier(pos) -> BarrierPlaced { food_cleared: f32, evicted: Option<CreatureId> }` clears every type's density, evicts the occupant and sets the barrier; `remove_barrier(pos) -> bool`; the paint tool's `Barrier` and `EraseBarrier` arms call them (so paint now clears every type) and `PaintStats` is unchanged. `set_barrier` stays the raw primitive for terrain seeding, the lab and tests. |
| 8 | **Removal** | In `Simulation::remove_creature`, after the cause: cause `ExternalRemoval` drains every slot into `food_removal_discarded_by_type`; any other cause drops each slot's food on the creature's cell through `add_food`, booking the applied amount to `food_death_dropped_by_type` and the rest (a full cell, or a cell already painted a barrier) to `food_death_drop_overflow_by_type`, the failed death drop. `remove_creature` is the one removal path (T30.F06 invariant 6), so a drop happens exactly once. |
| 9 | **Reconfiguration** | `Simulation::reconfigure(config)` is the one runtime reconfiguration operation: it sets `config`, calls `world.reconfigure_food`, grows the material-flow vectors to the new type count (never shrinks them: cumulative history keeps a retired type's rows), and when the food catalog's shape changed drains every slot whose type index is at or past the new catalog into `food_reconfigure_discarded_by_type[type]`. A lowered `max_density` leaves carried food as it is: the bound applies at placement by invariant 4. `patch_config` calls it in place of its two writes (audit A1). |
| 10 | **Material ledger** | `ledger::MaterialFlows { food_picked_up_by_type, food_placed_by_type, food_death_dropped_by_type, food_death_drop_overflow_by_type, food_removal_discarded_by_type, food_reconfigure_discarded_by_type: Vec<f64> }` in `SimStats.material_flows`, with `MaterialFlows::book(row, type, amount)` growing every vector to `type + 1` on demand and never shrinking (unlike `food_intake_by_type`, which is energy and not this feature's). Carried stock is a population reading owned by readers: `PopulationCensus::food_carried_by_type() -> Vec<f64>` over the living creatures' slots (the `pending_births` shape), which the CLI, server and telemetry read; the simulation keeps no per-tick cache of it. Conservation, a test: per type index, `picked_up = placed + death_dropped + overflow + removal_discarded + reconfigure_discarded + census carried` within `f32` rounding over the run, including a catalog shrink after a pick-up. |
| 11 | **Counters** | `SimStats.carrying: CarryTotals { pick_up: KindTotals, place: KindTotals }` with `KindTotals { attempted, applied, rejected: u64, by_result: HashMap<ActionOutcome, u64>, by_slot: [u64; CARRY_SLOT_COUNT] }` (`by_slot` counts applied acts per slot index: the per-slot-use reading); `last_tick_actions: LastTickActions([u32; ACTION_TYPE_COUNT])` indexed by `ActionType` replaces the six `last_tick_*` fields (audit A6), the exports keep today's key strings and gain `pick_up`, `place`. `DeathCause` gains `ActionPickUp` (`action_pick_up`) and `ActionPlace` (`action_place`). The commit step's `record_totals` gains the two arms; `record_action_attempt` and the per-type charge arrays widen by `ACTION_TYPE_COUNT`. |
| 12 | **Inputs** | `StaticIntrospectionKey::{CarriedSlot0, CarriedSlot1, CarriedSlot2, CarriedSlot3}`, width 1, read from `BodyView.carried_codes` (`CarriedSlots::codes`) through `StaticInputs.carried` and `resolve_static`. Each is one row of the T30.F20 vocabulary (`contracts/input_key.rs` `input_keys!`): `CarriedSlot0 => [fixed StaticIntrospection(StaticIntrospectionKey::CarriedSlot0)]` and so on, placed after `OwnBlue` (catalog order; `InputKey::of`'s exhaustive match forces the rows). Everything else derives: the sampler's buckets (`BUCKET_COUNT` 34, weight 1 each, the draw order of every existing key unchanged), `input_use::Family` (no per-key arm; `VERSION` becomes `input-use-v6` because four families join the readings), the server's generated wire `InputKey` and `InputKey.ts` (26 members, catalog order), and the frontend label map `Record<InputKey, …>`, which gains its four entries or fails `tsc`. The sampled trace projections that enumerate `StaticInputs` by hand carry the four codes as `carried: [f32; 4]`: `runtime/trace/domain.rs` `StaticInputsSnapshot`, the server's `StaticInputsSnapshotPayload` (generated TS) and `windows.rs::tick_attributes`; commit 3's wire check covers that passage. The founder wires none. |
| 13 | **Reach and pins** | The founder wires no `PickUp` or `Place` sink and no slot input, so its own commits are unchanged; kind draws run `0..6`, sink draws 57 / 128, field draws `0..7`, bucket draws `0..34`, `RetargetBundle`'s complement over five kinds. Every mutation-on pin, deterministic block and census pin moves and is re-pinned with that cause; `neighborhood-coverage-v5` (57 sink rows), `input-use-v6`, `CommitCounts` width 7, `ActionVotes`/`PreviousPassVotes` width 57; the lab's `GENOME_FORMAT` +1; `PROTOCOL_VERSION` `v3alpha20`; `cases[i].carrying` census pins added. |
| 14 | **Surfaces** | Creature detail gains `carried: [CarriedSlotWire or null; 4]` (`{ kind: "food", food_type, amount }`), shown in the inspector's vitals; the stats dock's action rows gain the two kinds beside give; window action labels `pick_up:{d}`, `place:{d}`; the goal summary gains a `carrying` case block (invariant 11's totals, the material flows, the census's carried stock at the end by type) in `KEPT_CASE_BLOCKS`. |
| 15 | **Reference docs** | Sentences naming catalog sizes, kinds, fields, action codes, death causes, the input list and paint rules are brought to the code: `v3-graph-backend-spec`, `v3-mesh-execution-spec`, `v3-mutation-spec`, `v3-vm-isa-spec`, `v3-sensor-spec`, `v3-tick-orchestration-spec` (death drops), `v3-creature-lifecycle-spec`, `v3-runtime-config-spec` (the two costs), `v3-server-api-protocol-spec` (detail, outcomes, version), `v3-world-grid-spec` (barrier and food operations). |

## Architecture

Owners touched ([`docs/architecture.md`](../../architecture.md) section 3):
`contracts` (kinds, fields, outcomes, `CARRY_SLOT_COUNT`, the slot keys),
`config` (two costs), the ledger (`MaterialFlows`), world (`add_food`,
`place_barrier`, `remove_barrier`, paint on them), `sensors` (the four
static reads through `BodyView`, never the record), `runtime` (the decoder),
`mutation` (four bucket rows), `creature` (`CarriedSlots` and its rules),
`simulation` (the two transactions, the death-drop and reconfiguration
operations, the derived records), readers (`input_use` families; the
carried-stock census in `PopulationCensus`, the one population calculation
this feature adds, so the simulation caches no population sum) and the
outer crates, which only export, serialize and show. Shared rules this
feature changes and their owners: the move base, composed at
`simulation::actions::move_effort` (T30.F06 invariant 3) with the body's
factor from `creature::body::move_factor`, which gains the load term there
and nowhere else; the food bound, the food owner's `max_density`, applied
by `add_food` (invariant 7) so placement and drops reuse one clamp; removal,
`Simulation::remove_creature` (T30.F06 invariant 6), which now settles
carried food; runtime reconfiguration, which moves from the server into
`Simulation::reconfigure` (audit A1). Section 4's world-facing record
already names carried slots; no boundary changes, no section 5 debt exists,
and `docs/architecture.md` is unchanged by this feature. The input
catalog's hand-kept parallel lists (audit A8, debt G30) are paid by
T30.F20; this feature adds its four keys as four vocabulary rows, from
which the sampler, the readers, the wire and the label map derive.

## Telemetry

| Signal | Kind | Source | Context carried |
| --- | --- | --- | --- |
| `petri.run.pick_up_actions_attempted`, `_applied`, `_rejected`; `place_actions_attempted`, `_applied`, `_rejected` | counter (Sum), `always_names` | `CarryTotals` from the commit step | `petri.run_id` |
| `petri.run.pick_up_actions_by_result`, `place_actions_by_result` | counter by `petri.result` (`ActionOutcome` keys); in `keyed_names` only where the dashboards check's workload records an attempt (a blind attempt counts a key), otherwise in neither list (readings, rulings Q2) | the same | `petri.run_id` |
| `petri.run.pick_up_by_slot`, `place_by_slot` | counter by `petri.slot` (`0`–`3`, a fixed literal set) | `KindTotals::by_slot` | `petri.run_id` |
| `petri.run.material_flows` | counter by `petri.flow` (`food_picked_up`, `food_placed`, `food_death_dropped`, `food_death_drop_overflow`, `food_removal_discarded`, `food_reconfigure_discarded`) and the food type's decimal index, retired indices included | `MaterialFlows` | `petri.run_id` |
| `petri.tick.food_carried_by_type` | gauge by food type index, sampled at the snapshot tick | `PopulationCensus::food_carried_by_type` at the snapshot | `petri.run_id` |
| `petri.tick.actions` | existing gauge family, `petri.action` gains `pick_up`, `place` | `LastTickActions` | existing |
| `petri.run.energy_flows` rows `action_charge.pick_up`, `.place`, `failed_action_effort.pick_up`, `.place`; `deaths_by_cause` keys `action_pick_up`, `action_place` | existing families over `ActionType::ALL` and `DeathCause::ALL` | the charge arrays, mortality | existing |
| `petri.config.energy.costs.handling_cost`, `.load_per_slot` | recorded configuration on the `actions` phase span and the `creature_window` root; `run.started` body | `SimulationConfig` | beside the other `energy.costs.*` |
| creature detail `carried`; action-log `outcome` variants and `food_type` on pick-up and place; window action labels | existing records and spans | the record, `Applied.food_type` | protocol `v3alpha20` |
| goal summary `carrying` block per world | per-world block | the same counters and flows | reported in the readings file, zero included |

## Verification Plan

**Question.** F01 claims that a committed pick-up moves the target cell's
densest food into the named empty slot, a committed place moves what fits
from the named slot onto the target cell, every unit picked up is accounted
for as placed, dropped, overflowed, discarded or still carried, a loaded
creature pays `1 + 0.05 × slots` on its move base and an empty one exactly
today's cost, and the founder population still lives; a failing fixture, a
conservation identity that does not close, a changed founder-only trajectory,
or a viability failure shows it wrong. The pick-up and placement counts at
2,000 ticks are a reading, zero included, and cannot show it wrong.

| Check | Declared | Reason |
| --- | --- | --- |
| Benchmark profiles | `gate + goal`, viability first (`cargo test -p v3-core --test viability` before the gate) | the track note names F01 "viability first, gate + goal": a creature-authored pressure the standard baseline contract reads in the three goal worlds, and a vote-vector, field, input and record widening whose cost the gate reads; goal-long is rationed to F02, the track's one carrier, which inherits this row and reads caching over the long run (`Deferred:` below). |
| Slow tests (`make rust-test-slow`) | `run` | `crates/v3-lab` changes: `eval.rs` passes the load argument and `summary::GENOME_FORMAT` moves with the catalog. |

## Implementation Tasks

Three commits in dependency order, tests first in each; every re-pin
carries its cause from invariant 13.

| Commit | Lands | Verified by |
| --- | --- | --- |
| 1 owners (behavior-preserving) | `CarriedSlots` and the record field (2); `add_food`, `place_barrier`, `remove_barrier`, paint on them (7); `MaterialFlows` and the census's `food_carried_by_type` (10); the removal settlement on empty slots (8); `Simulation::reconfigure` and the server call (9); `LastTickActions` and `VoteKind::action_type()` with the exports reading them (11, A6, A7) | unit tests of each operation (the applied-change return, every-type clearing, eviction, grow-only flow vectors on a catalog change, the census sum); the gate's `deterministic` block and nine counters equal to the T29.F04 epoch; paint's cleared-cell stats unchanged |
| 2 kinds | the catalog, fixture and decoder (1); the two transactions, outcomes, `Applied.food_type` (3–5); the load term and costs (6); the drop and discard rules on filled slots (8, 9); counters, causes, records (11); telemetry, tracking's `carrying` block and pins, server and frontend surfaces (14); reference docs (15); re-pins, cause "kind draws `0..6`, sink draws 57 / 128, field draws `0..7`" | fixtures per outcome and per rule (the action-to-world path with a real `Simulation`: pick up, carry across a move, place, eat from the ground; the remainder rule and the absorbed-placement `NoRoom`; drop on death, discard on paint eviction and on a catalog shrink after a pick-up; the load factor at 0 and 4 slots); the conservation test; founder-only digests unchanged; every moved pin re-pinned |
| 3 inputs | the four slot keys as four vocabulary rows, `BodyView`, the trace projections, `input-use-v6`, the four labels (12); sensor spec; re-pins, cause "bucket draws `0..34`" | a read test per slot code through the sensor pipeline; the vocabulary's own inversion and sampler/universe tests passing at 26 keys; the generated-types test; every moved pin re-pinned |

- [x] Commit 1 (owners).
- [x] Commit 2 (kinds).
- [x] Commit 3 (inputs).
- [x] Verification Plan: viability first, then gate and goal through the
      benchmark specialist; the slow tier at Close; epochs re-pinned in the
      closing commit.

## Verification

- [x] `cargo test -p v3-core --test viability` -> pass (30 tests), run first
      after each of the three commits, before the gate.
- [x] Focused tests: `cargo test -p v3-core carry` (slots, transactions,
      removal, reconfigure, conservation, load, decode, sensor reads) 50 + 1,
      `cargo test -p v3-core paint` (helpers) 12, `cargo test -p v3-cli bench`
      (pins, `carrying` block) 155, `cargo test -p v3-server` (wire, generated
      types) 184, `cargo test -p v3-telemetry` (families) 82 -> pass; names
      and counts in the readings file.
- [x] Crate suites: `cargo test -p v3-core` (and `--features telemetry-seams
      window_seam`, 22), `-p v3-lab` (214) pass; `cargo test -p v3-cli
      --no-fail-fast` passed except `tests/bench.rs`
      `gate_profile_has_no_severe_regression_against_series_references`,
      which read the `vm_steps` severe against the then-current T29.F04
      series entry (+197 %); the severe is accepted and the gate epoch
      re-pinned to this feature's summary (Exception below), so the test
      reads its own epoch under `make check` at Close. `cargo check
      --workspace --all-targets`, `cargo fmt --all --check`,
      `make rust-clippy`, frontend `tsc --noEmit`, `biome check` and
      `vitest run` (695) clean.
- [x] `scripts/telemetry-dashboards-check` (seed 7, T 6908, three runs) ->
      exit 1 on one pre-existing panel. The workload keys
      `pick_up_actions_by_result` and `place_actions_by_result`, both stored,
      so both stay in `keyed_names`.
      `petri_run_mutation_added_node_world_inputs_by_operator_total` is
      unkeyed on two identical runs, a trajectory effect of the `0..34`
      bucket draws (readings, ruling Q3), so it left `keyed_names` and the
      map-families check passes on the third run (59 names), and every other
      check and panel on that run passes. The `> 0` panel "petri-performance /
      Brain compute per creature-tick" is empty on all three runs and
      reproduces at main: seed 7's last living tick is 145 at HEAD, 185 at
      `f80c7ba39` and 150 at main, under a second of wall time, while the
      first 1,000 ms snapshot lands at ticks 695, 828 and 734 with population
      0, so no snapshot precedes extinction at any build, `creature_ticks`
      stays flat and the panel is empty by construction (the cognition
      series is present and increasing). A pre-existing condition of the
      check's workload, outside this feature (readings, Q4 evidence); no
      panel, threshold or script change.
- [x] `make check` -> exit 0; `make rust-test-slow` -> exit 0 (6 passed) at
      Close, tested commit `4a5860430`.
- [x] Gate: summary at `docs/progress/features/t28-f01-carrying-and-food-caching.json`, raw under
      `.bench-artifacts/t28-f01-carrying-and-food-caching/` (severe `vm_steps`, accepted, Exception below), series entry and the re-pinned epoch, no full report staged.
- [x] Goal: summary at `docs/progress/features/t28-f01-carrying-and-food-caching-goal.json`; the
      readings file holds per world: pick-ups and placements by result and by
      slot, material flows, carried at the end, `food_density_total`,
      persistence, each with the effective config identity, zero included.
- [x] Standard baseline: the mechanism is on by default (two costs in
      `energy.costs`, no recipe override), so the ordinary goal run exercised
      it in Orchards, Canyon and Confluence with applied pick-ups and
      placements in each (Measured verdict); the fixture in commit 2 is the
      action-to-world evidence.

## Performance and Goal Impact

**Predeclaration — written before the run.** Natural analog:
scatter-hoarding and seed dispersal; the mechanism reaches creatures through
two directed vote kinds, two decoded fields, four self inputs, the move
charge of a loaded body and the drop at death, with no configured amount:
the constants are the handling base (0.05, under the floor), the load share
(0.05 per slot) and the slot count. Compute: eighteen more vote cells, two
more fields and four more inputs per pass, a 4-slot array per record, a
multiply-add per move, a drop per death, a census sum per sample. Gate
wall-clock is expected within the ordinary thresholds against the T29.F04
epoch; the deterministic blocks move because every birth draws over the
widened catalog. The gate and goal epochs are re-pinned in the closing commit.

| Reading | Expected | A different reading says |
| --- | --- | --- |
| Founder-only trajectory (draws disabled) | identical to today: no founder sink, input or slot changes, and the load factor is 1 at zero slots | a difference is a defect in commit 1 or the load term |
| 2,000-tick persistence, three worlds | an observation, not an equality claim: the evolving population runs under a wider catalog, four more inputs and whatever carrying it discovers; a difference from the T29.F04 goal epoch is attributed (draw widening; `carrying` occurrences) and recorded | — |
| `carrying` counts, by result and by slot | reported per world, zero included; the founder wires nothing, so a 2,000-tick zero is inconclusive (the long-run reading is F02's); rejected acts expected to dominate while sinks are blind; slot 0 expected to dominate while the fields are unwired (rounded 0) | an applied pick-up with no `food_picked_up` flow, or a placement with no `food_placed` flow: a defect |
| Conservation identity | closes per type within rounding in every world | a residual: a defect |
| `food_density_total`, grazing readings | no predeclared direction: carrying moves food, it does not create it | — |
| `mortality.by_cause.action_pick_up`, `action_place` | near zero: the charge is the floor | — |
| Gate per-creature-tick counters | `actions_applied`, `passes`, `decided_passes`, `births` within the ordinary thresholds; `mesh_hops`, `vm_steps` may move by the widened draws | a severe level: attribute before accepting; a compute change beyond the widening and the draws is a defect |

**Measured verdict.** Viability first: 30 passed. Both profiles ran once at
`d32465263` (summaries record `dirty: true`, the bench's own outputs in the
tree, as every prior goal summary does). Gate
(`make bench PROFILE=gate FEATURE=t28-f01-carrying-and-food-caching`, CLI exit 3,
make exit 2): `severe=true` against the T29.F04 epoch, `vm_steps` only (0.089602
vs 0.030125 per creature-tick, +197.43 %; every other counter within 1.3 % or a
decrease, `plasticity_updates` −35.2 %), seed 11 carrying the whole move and a
30-bucket scratch run matching commit 2 on every counter (readings, `vm_steps`
attribution). Goal (`make bench PROFILE=goal FEATURE=t28-f01-carrying-and-food-caching`,
CLI exit 3, make exit 2): `severe=true` against the T29.F04 goal epoch on `vm_steps`
(+159.64 %) and `plasticity_updates` (+62.47 %); other counters `mesh_hops` +9.8 %,
`actions_applied` +9.0 %, `passes` +6.0 %, `births` +1.7 %, `decided_passes` −49 %.
Per seed against the epoch the moves carry mixed signs, the lineage composition of
reshuffled trajectories and not a per-pass cost (the mechanism adds no VM
instruction and no plastic edge):

| Seed (world) | `vm_steps` | `plasticity_updates` | `decided_passes` |
| --- | --- | --- | --- |
| 11 (Orchards) | 0.618 → 1.806 (+192 %) | 9.32 → 7.84 (−16 %) | −62 % |
| 22 (Canyon) | 0.742 → 0.234 (−68 %) | 4.09 → 5.39 (+32 %) | −96 % |
| 33 (Confluence) | 0.585 → 1.713 (+193 %) | 6.16 → 19.38 (+215 %) | +267 % |

All three severes are accepted by the user as trajectory effects of the
catalog widening (Exception below); the gate and goal epochs are re-pinned
to this feature's summaries. All three worlds persist: Orchards 4,624 final /
3,478 minimum (epoch 6,508 / 3,774, −29 % / −8 %), Canyon 1,570 / 14 (1,537 /
12), Confluence 5,978 / 403 (6,595 / 475); the Orchards fall is an
observation, attributed to the reshuffled draws and to 74,337 energy of
pick-up and place charges, 97 % of them failed blind attempts, 3.6 × the
world's noop spend. Carrying occurs in every world: pick-ups applied 2,944 /
336 / 5,569 of 85,956 / 8,065 / 131,424 attempts and placements 347 / 40 /
876 of 97,263 / 9,093 / 159,227 (Orchards / Canyon / Confluence), all in slot
0; `SlotOccupied` and `SlotEmpty` dominate; the conservation identity closes
within 1e-6 per type in every world; no applied act lacks its flow. Deaths by
`action_pick_up` / `action_place`: 446 / 432, 39 / 41, 1,005 / 669, that is
0.52 % / 0.44 %, 0.48 % / 0.45 % and 0.76 % / 0.42 % of attempts, the band of
the other floor-priced blind acts (Orchards give 0.50 %, steal 0.41 %) and
0.17 % of all Orchards deaths beside `action_noop`'s 724: the predeclared
"near zero" as a share of deaths. Details in the readings.

- Summaries: [gate](../../progress/features/t28-f01-carrying-and-food-caching.json),
  [goal](../../progress/features/t28-f01-carrying-and-food-caching-goal.json).
- Full readings: [`docs/progress/readings/t28-f01.md`](../../progress/readings/t28-f01.md).

## Success Criteria

- [x] A creature picks food from a neighbouring cell into a named slot, pays
      `1 + 0.05 × occupied` on its move base while carrying, and places it on
      another neighbouring cell, where it can be eaten or grows; the four slot
      inputs read 0 or 1; every failure pays the handling effort and keeps the
      slot as it was.
- [x] Material is conserved: pick-ups, placements, death drops, overflow,
      administrative and reconfiguration discards are named ledger rows and
      the identity closes in every goal world.
- [x] `place_barrier`/`remove_barrier` carry the paint rules, clearing every
      food type, and are tested on their own.
- [x] Gate and goal summaries stored; the goal readings report pick-ups,
      placements, per-slot use and sinks per world, zero included; viability
      and the slow tier pass.

## Notes for AI Agents

- Decision: audit A1–A7 are in-feature (commit 1 and 2); A8 (the
  hand-kept input lists) was paid by T30.F20 before this feature's
  implementation (closed on main at 8961a16a5), so no accept and no marker.
- Deferred: the long-run caching reading (whether placed food is returned to
  and whether carrying persists) to T28.F02, the track's goal-long carrier.
- Decision: prerequisite first (user, 2026-11-02, answering round 1's
  `step-back:` on the input vocabulary, readings R1-SB1 and R2-1, option
  "Prerequisite row first"): "Add a new row that repairs the input
  vocabulary and make T28.F01 depend on it. It gets a track-design review
  and is committed on main, then this run stops. F01 resumes after the
  repair lands." The row is T30.F20, landed at 8961a16a5; this feature
  depends on it and adds its keys through its vocabulary (invariant 12).
- Decision: a pick-up takes the cell's densest type; a later row may make the
  type a decoded choice on per-slot-use evidence (readings, options table).
- Exception: the gate `vm_steps` severe (+197 %, all from seed 11) and the
  goal `vm_steps` (+160 %) and `plasticity_updates` (+62 %) severes are
  accepted (user, 2026-11-02, "Accept all three": "Record them as accepted
  trajectory effects, re-pin the gate and goal epochs to T28.F01, then run
  make check and the slow tier and close."), asked with the Orchards −29 %
  and carrying-use context; a trajectory effect of the widened draws, not a
  per-pass cost (Measured verdict); gate and goal epochs re-pinned to the
  T28.F01 summaries.
- Cost: `/usage` totals not collected in-session (a user command); implementer passes 4 (build, self-review, remediation, Q4 evidence) with advisor consults 3, 2, 2, 2; spec-owner resumes after the Plan step 6 (Q1–Q2, Q3, Q4, Q5, acceptance record, plus the re-plan after T30.F20); Codex spec challenge rounds 3, final verdict ready; final review findings: correctness 2 P1 (gate severe, accepted by the user; dashboards check, resolved as pre-existing), design 0, code health 1 P2 (fixed); one benchmark specialist pass.
