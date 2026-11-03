# T28.F02 — Digging and Building

**Status**: In Progress
**Last updated**: 2026-11-03
**Feature**: T28.F02
**Track**: [T28 — Niche Construction](../../roadmaps/t28-niche-construction.md)

## Goal

Burrows and walls (burrowing mammals dig, termites and beavers build): a
creature's `PickUp` aimed at a barrier digs it out of the ground into the
named empty slot, and its `Place` from a slot carrying a barrier builds it on
a free neighbouring cell, burying the food there. Walls stay after their
makers leave or die: a death drops each carried barrier on the archived
N/E/S/W rule. Every barrier move is one mechanics transaction whose counts
sit in the material ledger beside food, food a built barrier buries is a
named sink, and both conservation identities close. Creature edits reach
clients as barrier-mask updates. All three goal worlds hold barrier material,
and the goal readings report digs, builds, the wall count over
time, and the final mask's largest open component and occupied regions,
zero included.

## Non-Goals

- New vote kinds, sinks, action parameters or config parameters (track note:
  "It adds no sinks or parameters"); a barrier weight, a dig cost apart from
  `handling_cost`, decay, upkeep, ownership or a construction reward (user,
  2026-10-20: "all movable, no decay").
- Provenance metadata telling built from seeded barriers; a tick-zero mask
  copy counting seeded walls still standing.
- A ledger for administrative barrier edits (paint, pattern apply), which
  stay outside the material identities as F01 left food paint.
- Backward compatibility: the action-log `food_type` field and the
  whole-payload resend on barrier changes are replaced, not kept beside.

## Inputs and Invariants

| Input | Where | What it fixes |
| --- | --- | --- |
| Row and Notes | `t28-niche-construction.md` F02 row, Track Success Criteria; Notes "Simulation mechanics owns …", "User decisions (2026-10-20)", "F01 lands `WorldState::place_barrier/remove_barrier` …", "F02 owns food displaced or destroyed …", "Both are creature-authored pressures …", "Verification" | transactions, movable non-decaying barriers, the non-evicting build, the publication fixture, the buried-food sink, barrier death drops, the readings, viability-first gate + goal + goal-long |
| Design note | `docs/strategy/interaction-features-design-2026-10-20.md` §3 E ("Pick-up takes what the target cell holds … a barrier, else one bite of food"; "A barrier needs a free, unoccupied cell"; "E2 adds no new sinks"; the habitat options), §6, §7 rulings 2–3 | the action shape, the no-new-sinks reading, Canyon drift as a finding |
| Prior art | `docs/strategy/interaction-features-prior-art-2026-10-20.md` §5 | analogs; the decay lesson the user overruled |
| Archived contract | `docs/archive/program-1/specs/roadmap/t06-f01-…md` "Persistence and death contract" | N/E/S/W drop per slot index, blocked target destroys, exactly once at the removal point, administrative removal discards |
| T28 design review | [t28-design-review.md](../../progress/readings/t28-design-review.md) F1 | the creature-edit → publication → client-update fixture is F02's |
| T28.F01 | spec invariants 2–4, 7–8, 10–14; Performance predeclaration | `CarriedSlots`, `carry_target`, `apply_pick_up`/`apply_place`, `place_barrier`/`remove_barrier`, `settle_carried`, `MaterialFlows`, `CarryTotals`, slot codes, the `carrying` case block, goal epoch `t28-f01-carrying-and-food-caching-goal.json` |
| Code | `creature/carry.rs`; `simulation/actions/{carrying,transaction}.rs`; `simulation/{simulation,stats}.rs`; `simulation/tick/actions.rs`; `kernel/{world,paint}.rs`; `kernel/ordinary_food/mod.rs`; `ledger/mod.rs`; `contracts/actions.rs`; `neighborhood/population.rs`; `v3-server/src/{http/creature.rs,transport/{action_log,protocol}.rs,query/projection.rs,ws.rs,types.rs}`; `v3-cli/src/bench/{tracking,run,schema,artifacts,census_pins}.rs`; `v3-telemetry/src/metrics.rs`; `experiments/worlds/orchards-in-grassland.json` | the shapes named below |
| Readings | [t28-f02.md](../../progress/readings/t28-f02.md) | options weighed, audit A1–A5, challenge rounds |

The invariants state the closing state.

| # | Invariant | Rule |
| --- | --- | --- |
| 1 | **Carried barrier** | `Carried` gains `Barrier` (one unit, no fields); `code()` reads 2. The slot inputs, `occupied()` and the load term need no other change: a barrier occupies a slot like food. |
| 2 | **Dig** | `apply_pick_up`, after the handling effort and the `SlotOccupied` check: target off-world → `Blocked`; target a barrier → `world.remove_barrier(target)`, `store(slot, Barrier)`, `BarrierFlow::Dug` +1, `Success` with amount 1 and `material` `Barrier`; otherwise F01's food path unchanged. A barrier cell holds no food and no creature, so nothing else moves. |
| 3 | **Build** | `apply_place`, after the handling effort and the `SlotEmpty` check: a food slot follows F01 unchanged; a barrier slot calls `raise_barrier(target)` (invariant 4); a refused target (off-world, a barrier, or occupied) → `Blocked` with the slot unchanged; a raised one empties the slot, `BarrierFlow::Built` +1, `Success` with amount 1 and `material` `Barrier`. `ActionOutcome::Blocked`'s doc adds the occupied build target. |
| 4 | **One raise rule** | `simulation::actions::carrying::raise_barrier(world, material, pos) -> bool` (audit A5) is the one creature-side raise: it refuses a cell the world's free-cell predicate `WorldState::is_valid_target_cell` rejects (a barrier or an occupant); otherwise `world.place_barrier(pos)` (whose `evicted` is then `None`) and books each cleared type's amount as `MaterialFlow::FoodBuried`. The Place transaction and the death drop call it; paint keeps `place_barrier`'s evicting rule. A raised cell keeps its fertility, grazing and depletion state; a dug cell grows by the ordinary rule from that state. |
| 5 | **Per-type clearing** | `FoodResource::clear_cell` and `BarrierPlaced.food_cleared` return the cleared density per type, nonzero types only (`Vec<(OrdinaryFoodTypeId, f32)>`, audit A4); paint counts a cell in `food_cleared_cells` when that list is non-empty; `PaintStats` is unchanged. |
| 6 | **Death drop** | `settle_carried` on a barrier slot: cause `ExternalRemoval` → `BarrierFlow::RemovalDiscarded`; any other cause resolves slot `i`'s neighbour in `[N, E, S, W][i]` from the death cell and calls `raise_barrier`: raised → `DeathDropped`, refused or off-world → `DeathDropDestroyed`. Slots settle in index order against the current world, so an earlier drop can block a later one; the dying creature still occupies its cell while it settles (it leaves the grid after), so a wrap alias onto the death cell is refused. Food slots keep F01's rule. `remove_creature` stays the one removal path, so each drop happens once. |
| 7 | **Ledger** | `MaterialFlow` gains `FoodBuried` (`food_buried`): ground food a creature-raised barrier cleared. `ledger::BarrierFlow` (`keyed_enum!`): `Dug` `barrier_dug`, `Built` `barrier_built`, `DeathDropped` `barrier_death_dropped`, `DeathDropDestroyed` `barrier_death_drop_destroyed`, `RemovalDiscarded` `barrier_removal_discarded`; `MaterialFlows` holds `[u64; BarrierFlow::ALL.len()]` beside the food rows, with `book_barrier(flow)` and `barriers(flow) -> u64` (audit A3). `PopulationCensus::barriers_carried() -> u64` counts carried barriers; `food_carried_by_type` skips them. |
| 8 | **Identities** | Tests, over any run with no administrative barrier edit: (a) F01's food identity per type, unchanged (`food_buried` is ground food, outside it); (b) `dug = built + death_dropped + death_drop_destroyed + removal_discarded + census carried`; (c) `barrier_count(t) = barrier_count(0) − dug + built + death_dropped`. `WorldState::barrier_count() -> u64` counts the grid. |
| 9 | **Applied material** | `contracts::Material { Food(OrdinaryFoodTypeId), Barrier }` (audit A2). `Applied.material: Option<Material>` replaces `food_type`; `creature::action_log::ActionLogEntry.material` replaces `food_type` (an eat logs `Food(type)`, a carry act its applied material, other kinds `None`); the server's `ActionLogEntry` serializes it as `{ kind: "food", food_type }`, `{ kind: "barrier" }` or `null`. |
| 10 | **Publication** | `ProjectionStore::publish_ws_frame` reports a barrier-mask change apart from a static change (dimensions, food types, fertility) (audit A1); both advance the one `world_static_revision`. The snapshot carries `static_base_revision`, the revision of the last non-barrier static change; each session records the revision of the last full `world_static` it was sent (the subscribe priming sends one). On a barrier-only change `ws.rs` sends `world_barriers { world_static_revision, barrier_mask }` when the session's full revision is at or past the base, and a full `world_static` otherwise; a `RecvError::Lagged` receiver sends a primed batch (full `world_static` and the view) before it resumes, so a dropped notice never leaves a client on a stale base. The frontend world-view store replaces only its mask and revision from `world_barriers`. `PROTOCOL_VERSION` `v3alpha21`. Server tests: a creature's dig and build committed in a tick reach the subscribed client as the changed mask at the advanced revision (design review F1); a session that missed a full static change and then sees a barrier edit receives a full `world_static`. |
| 11 | **Surfaces** | `CarriedSlotWire` gains `Barrier` (`{ kind: "barrier" }`); the inspector's vitals show a barrier slot apart from food. The world's flood fill becomes `WorldState::passable_components() -> PassableComponents` (a component label per open cell and each component's size), from which `passable_connectivity` derives unchanged. Readers own the occupied count: `neighborhood::occupancy::region_reading(sim) -> RegionReading { connectivity: PassableConnectivity, occupied_components: u64 }`, the open components holding at least one living creature's position, one flood fill per call; the bench's tick-zero reading calls it. |
| 12 | **Readings** | Goal case block `construction` (in `KEPT_CASE_BLOCKS`): the five barrier flows, `food_buried` per type, `barriers_carried` at the end, `barrier_cells_tick_zero`, `barrier_cells_final`, `tick_zero_occupied_components`, and `final_region` (the run-end `RegionReading`); `SampleBlocks` gains `barrier_cells` and `construction_counts` (cumulative applied pick-ups and placements, `barrier_dug`, `barrier_built`), both `Retention::Kept`: the wall count and the construction and caching activity over time, so the long run reads them after the founding crash. The `carrying` block's flows gain `food_buried`. Census pins cover the new fields. |
| 13 | **Orchards** | `orchards-in-grassland.json` gains one terrain entry, Confluence's boulder form at about half its density: `{"params": {"pattern_type": "Noise", "density": 0.005, "cluster_size": 3}, "seed": 1105}`, so its goal run holds barrier material; Canyon and Confluence are unchanged. `experiments/worlds/README.md`'s Orchards paragraph and applied-readings row follow from `world inspect`; the previews are regenerated. |
| 14 | **Reference docs** | Sentences naming barrier mutation, slot contents, death drops, the action log and world-static invalidation are brought to the code: `v3-world-grid-spec`, `v3-tick-orchestration-spec`, `v3-creature-lifecycle-spec`, `v3-sensor-spec` (code 2), `v3-server-api-protocol-spec`, `v3-server-query-projection-spec` §5. |

## Architecture

Owners touched ([`docs/architecture.md`](../../architecture.md) section 3):
`contracts` (`Material`, the `Blocked` doc), the ledger (`FoodBuried`,
`BarrierFlow`), world (`clear_cell`, `place_barrier`'s per-type result,
`barrier_count`, `passable_components`, barrier-only as today), `creature`
(`Carried::Barrier`), `simulation` (the dig and build arms, `raise_barrier`,
the barrier death drop in `settle_carried`), readers (`barriers_carried` in
`PopulationCensus`; `region_reading`, the one occupied-region count, since
section 3 gives every population calculation to readers) and the outer crates, which serialize, publish, export and
show. Shared rules this feature changes and their owners: the raise rule,
owned by the mechanics at `carrying::raise_barrier` and applied by the Place
transaction and `Simulation::remove_creature`'s settlement, so no caller
checks occupancy itself; the world's barrier edit stays
`WorldState::place_barrier`/`remove_barrier` (F01), which paint also uses;
world-static invalidation, owned by `v3-server/src/query/projection.rs`
`publish_ws_frame` and read by `ws.rs`, which now tells barrier changes
apart. No boundary changes, section 5 lists no debt these modules carry, and
`docs/architecture.md` is unchanged.

## Telemetry

| Signal | Kind | Source | Context carried |
| --- | --- | --- | --- |
| `petri.run.barrier_flows` | counter by `petri.flow` (the five `BarrierFlow` keys), `always_names` | `MaterialFlows::barriers` | `petri.run_id` |
| `petri.run.material_flows` | existing family, `petri.flow` gains `food_buried` | `MaterialFlow::FoodBuried` | existing |
| `petri.tick.barriers_carried` | gauge, sampled at the snapshot tick | `PopulationCensus::barriers_carried` | `petri.run_id` |
| `petri.tick.barrier_cells` | gauge, sampled at the snapshot tick | `WorldState::barrier_count` | `petri.run_id` |
| action-log `material`; creature detail `carried` barrier slots; `world_barriers` message | existing records and wire | `Applied.material`, the record, the publication | protocol `v3alpha21` |
| `petri.material` (`food` or `barrier`) on the window `action` span event, beside `petri.food_type` (food only) | span event attribute, absent when no material moved | `ActionLogEntry.material` (`v3-telemetry/src/windows.rs`) | the event's existing attributes |
| goal summary `construction` block and `barrier_cells` samples | per-world block | the flows, census, world | reported in the readings, zero included |

## Verification Plan

**Question.** F02 claims that a committed pick-up aimed at a barrier moves it
into the named empty slot, a committed place from a barrier slot raises it on
a free neighbour and books the food it buries, a death drops each carried
barrier by the N/E/S/W rule or destroys it, both identities close, the
founder-only trajectory of an unchanged world is unchanged, the founder
population still lives. A failing
fixture, an identity residual, a changed founder-only trajectory in Canyon or
Confluence, or a viability failure shows it wrong; the counts and the drift
are readings, zero included.

| Check | Declared | Reason |
| --- | --- | --- |
| Benchmark profiles | `gate + goal`, viability first (`cargo test -p v3-core --test viability` before the gate) | a creature-authored pressure the baseline contract reads in the three worlds at 2,000 ticks, and a carry-act widening whose cost the gate reads. The track note named F02 "gate + goal + goal-long (the track's one goal-long carrier)"; the user set this line on 2026-11-03: "We just ran a goal-long profile, I don't think we need to run one for this feature right now" (`Deferred:` below). |
| Slow tests (`make rust-test-slow`) | `not run` | no `crates/v3-lab` change: the lab's slow tests check determinism and rendering, not barrier trajectories. |

## Implementation Tasks

- [x] Commit 1 (`8b092f426`), behavior-preserving refactors: A2 `Material` in `Applied` and the action log (wire field included), A3 the barrier count array, A4 per-type clearing; seeded outputs byte-identical. The two sampled `applied_trajectory` digests hash the action-log JSON and move with the field rename; serializing the old field shape reproduces both, and the state-only and guard digests hold.
- [x] Commit 2 (`ecf82b9a9`), mechanism: A5 `raise_barrier` and invariants 1–4 and 6–8 with fixtures for dig, build, the refused targets, buried food, each death-drop branch and the identities (a proptest over action sequences for (b) and (c)). `CarriedSlotWire`'s barrier variant and the inspector's barrier slot land here, since the exhaustive match needs them.
- [x] Commit 3 (`12c37bce8`), surfaces: invariants 9–12, A1's `world_barriers` publication with the server fixture and the frontend store and inspector, telemetry families with their tests and `scripts/telemetry-dashboards-check` names, census pins.
- [x] Commit 4 (`1d1691767`), worlds and docs: invariant 13 (recipe, README, previews) and invariant 14.
- [x] Viability, then gate and goal through the benchmark specialist at `cf9674617`; readings and summaries stored (`0b9fc498f`).

## Verification

- [x] Focused tests at `dc044f829`: `cargo test --no-fail-fast -p v3-core -p v3-cli` → 19 binaries, 2,749 passed; `cargo test --no-fail-fast -p v3-telemetry -p v3-lab` → 7 binaries, 297 passed. At `a1867cfa4`: `cargo test --no-fail-fast -p v3-core -p v3-telemetry` → 14 binaries, 2,571 passed, `windows::tests::an_action_event_names_the_material_it_moved` (`petri.material` `food` or `barrier` only when a positive amount moved, so a `NoFood` eat carries none; `petri.food_type` whenever the record names a food type) included; `cargo fmt --all --check`, `make rust-clippy` and `cargo check --workspace --all-targets` exit 0. At `1d1691767` (unchanged since): `cargo test --no-fail-fast -p v3-server` with the publication fixtures `ws_a_creatures_dig_and_build_reach_the_subscriber_as_a_barrier_update` and `ws::tests::a_session_behind_the_static_base_gets_a_full_world_static_for_a_barrier_edit` passes; frontend `vitest run` → 696 passed (the `world_barriers` store test included), `tsc -b` and `biome check src/` clean.
- [x] Viability first: `cargo test -p v3-core --test viability` → 30 passed, at baseline `b33d70011`, after commit 2, at `1d1691767`, at `dc044f829` and at `a1867cfa4`.
- [x] Gate summary at `docs/progress/features/t28-f02-digging-and-building.json`, goal at `…-goal.json`; raw hash and bytes checked; series entries point to them; no full report staged. Both ran at `cf9674617` (goal `severe`, see Performance and Goal Impact). Goal-long: `Not run: Verification Plan` (user, 2026-11-03).

## Performance and Goal Impact

**Predeclaration — written before the run.** Natural analog: burrowing and
nest building (moles and prairie dogs dig, termites and beavers build), with
the built world inherited by later generations (niche construction). The
mechanism reaches creatures through the existing `PickUp`/`Place` sinks and
slot fields, the slot code 2, the barrier sensors and blocked moves, and
death drops; it adds no constant: the handling base (0.05) and load share
(0.05 per slot) are F01's. Compute: one branch per carry act, an O(1) grid
write per dig or build, a per-type clear per build, an O(cells) count per
sample and a flood fill at each case's end (as at tick zero). Gate wall-clock
is expected within the ordinary thresholds against the T28.F01 epoch; the
gate's founders wire no carry sink. Goal and goal-long compare against
T28.F01's goal epoch and T29.F02's goal-long reading (epoch T26.F02); the
readings name every feature closed since T29.F02.

| Reading | Expected | A different reading says |
| --- | --- | --- |
| Founder-only trajectory, Canyon and Confluence (draws disabled) | identical: founders wire no carry sink | a difference is a defect |
| Orchards | `inputs_changed` by the recipe; a small persistence change attributed to 0.5 % rock, no predeclared sign | — |
| Gate per-creature-tick counters | within the ordinary thresholds; `mesh_hops`, `vm_steps` may move with reshuffled trajectories | a severe level: attribute before accepting |
| Digs and builds, 2,000 ticks | digs in every world, most in Canyon, where F01's blind pick-ups at walls were `Blocked`; builds far fewer, slot 0 dominant; zero reported as zero | an applied dig or build without its flow: a defect |
| `barrier_cells` | non-increasing apart from builds and successful death drops; by identity (c) the fall is bounded by carried, destroyed and discarded barriers, a tiny share of Canyon's ~1.2 M walls at 2,000 ticks | a fall the identity does not explain: a defect |
| `final_region` | largest open component within a percentage point of tick zero at 2,000 ticks; occupied components reported with no direction; both a finding at 40,000 | — |
| 40,000 ticks | an observation: whether digs, builds and F01's caching persist past the crash, and the wall drift per world; no predeclared direction | — |
| `food_buried`, `food_density_total` | small; no direction | — |

**Measured verdict (2026-11-03, `cf9674617`).**

| Profile | Command | Exit (make / CLI) | `severe` | Verdict | Report |
| --- | --- | --- | --- | --- | --- |
| gate | `make bench PROFILE=gate FEATURE=t28-f02-digging-and-building` | 0 / 0 | false | all nine counters delta 0 against T28.F01 | raw `.bench-artifacts/t28-f02-digging-and-building/gate.json`, 175,987 B, sha256 `75bd193b…b94f` |
| goal | `make bench PROFILE=goal FEATURE=t28-f02-digging-and-building` | 2 / 3 | **true** | `decided_passes` 0.017056 vs 0.002075 (+721.98 %, severe); the other eight counters ok | raw `…/goal.json`, 7,487,851 B, sha256 `cf429058…8704` |
| goal-long | not run | n/a | n/a | not run by user decision 2026-11-03: "We just ran a goal-long profile, I don't think we need to run one for this feature right now" | none |

The goal severe is not predeclared; the user accepted it on 2026-11-03 ("Accept it") as a
trajectory effect: the counter counts passes a genome ends with a guarded Decide vote, a
heritable trait whose share follows lineage composition; F02 changes no runtime or mesh
code (gate counters identical to T28.F01, early trajectories identical until creatures act
on barriers), and per-pass work fell (passes −6.5 %, mesh_hops −7.6 %, vm_steps −46.7 %),
so it is not a compute cost. The pooled
`decided_passes` moved from Orchards 0.002584 to 0.015519, Canyon 0.000157 to 0.068070
and Confluence 0.002 to 0.0009 per creature-tick, and Canyon's trajectory differs from
T28.F01's after the early ticks (final population 1,570 to 2,239). The other predeclared
readings fit: Canyon and Confluence `inputs_changed` false, Orchards true; digs 11 / 288 /
61 (Orchards / Canyon / Confluence), builds 2 / 22 / 10, place slot 0 only; the
`barrier_cells` fall equals carried + destroyed + discarded exactly in all three worlds
(1, 96, 14); Canyon's largest open component 0.98057 to 0.98056 of passable cells.
The 40,000-tick reading is not taken. Series entries are added to `gate.closed` and
`goal_worlds.closed`; epoch baselines are unchanged.

- Summaries: [gate](../../progress/features/t28-f02-digging-and-building.json),
  [goal](../../progress/features/t28-f02-digging-and-building-goal.json);
  no goal-long summary (not run).
- Full readings: [`docs/progress/readings/t28-f02.md`](../../progress/readings/t28-f02.md).

## Success Criteria

- [ ] A creature digs a barrier into a named empty slot and builds it on a free neighbour, burying and booking the food there; every failure pays the handling effort and leaves slot and world unchanged.
- [ ] A death drops each carried barrier on the N/E/S/W rule or destroys it into its sink; an administrative removal discards; both identities close in every goal world.
- [ ] Creature edits reach a subscribed client as a `world_barriers` update at the advanced revision.
- [ ] All three goal worlds hold barrier material; gate and goal summaries stored; the readings report digs, builds, `barrier_cells` over time, and the final largest open component and occupied components per world, zero included; viability passes.

## Notes for AI Agents

- Decision: audit A1–A5 are in-feature (readings).
- Decision: Orchards gains a 0.5 % boulder scatter so the baseline contract's three-world requirement holds; the bench reports it as `inputs_changed`.
- Deferred: unpaid accept, F01's "whether placed food is returned to" reading: it needs placement-site attribution, which neither this row nor any other carries; F02 reports whether pick-ups and placements persist over 2,000 ticks (`construction_counts` per sample), not returns; payer proposed to the user at closure (rounds 1 and 2).
- Decision: the final review's correctness-lens P2 (`petri.material` on an eat that moved nothing) and code-health-lens P3 (`CarriedSlots::drain` left unused) are fixed: the span event gates `petri.material` on a positive amount in `v3-telemetry`, since `ActionLogEntry.material` deliberately names an eat's selected type whatever its outcome (the creature-detail wire documents it and `petri.food_type` reads it); `drain` and its test are deleted.
- Deferred: review step-back (design lens): crates/v3-cli/tests/bench_artifacts.rs:219 grows the inverse-feature recipe reconstruction (undo_t28_f02, ten stages); separate fixed precision-regression inputs from evolving goal-recipe identity pins. Reported to the user at closure; no row yet.
- Deferred: T28's goal-long reading, which the track Notes assign to F02 as the track's one carrier (whether digging, building and caching persist past the founding crash; each world's wall drift at 40,000 ticks), is not taken (user, 2026-11-03: "We just ran a goal-long profile, I don't think we need to run one for this feature right now"); the `construction_counts` and `barrier_cells` samples carry it whenever a goal-long next runs on this code; no T28 row remains to carry it.
