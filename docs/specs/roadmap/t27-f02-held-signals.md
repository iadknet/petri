# T27.F02 — Held Signals

**Status**: In Progress
**Last updated**: 2026-11-03
**Feature**: T27.F02
**Track**: [T27 — Social Signals and Exchange](../../roadmaps/t27-social-signals-and-exchange.md)

## Goal

Song and scent: a creature holds eight signal values, `signals: [f32; 8]`,
which it writes like memory through eight `WriteSignal(c)` graph sinks and a
`WriteSignal` VM opcode, and which are held until rewritten. Each of its
neighbours reads them, one tick later, as eight more facts of the
`NearbyCreature` slot it occupies, so meaning can arise from who sends what.
No channel carries an assigned meaning, and a signal costs nothing beyond the
compute that writes it. The track's one goal-long run carries every deferred
long-run reading the closed specs name.

## Non-Goals

- Any cost, decay, range or rule of its own: no energy charge, sustain cost,
  ledger flow, `NoOp` floor, decay, special range or config (user,
  2026-10-21).
- A sense of the creature's own signals; memory already holds its own state.
- Inheritance: signals are not part of T29.F03's inherited payload.
- A meaning, a target behavior or pressure tuning in any world.
- Display colour driven by signals (option B1, declined 2026-10-20).

## Inputs and Invariants

| Input | Where | What it fixes |
| --- | --- | --- |
| Row and Notes | `docs/roadmaps/t27-social-signals-and-exchange.md` F02 row; Notes "F02 follows `T25.F11`", "User decisions (2026-10-20)", "F02: `signal: [f32; 8]` …", "F02 depends on F03", "F02's signal writes …", "Verification" | Scope, the no-cost ruling, the bundle wiring, the deferred readings, the profiles |
| Design note | `docs/strategy/interaction-features-design-2026-10-20.md` §3 B, §7 decision 1 | Contract shape: writes travel in `MeshOutput`, no new `&mut` argument; zero use is a valid reading |
| Heredity | `docs/roadmaps/t29-heredity.md` Notes "F03 (user, 2026-10-22)": whether signals join the payload "is T27's decision" | Signals start at zero (T27 Notes) |
| Options and audit | [`docs/progress/readings/t27-f02.md`](../../progress/readings/t27-f02.md) | The write-path options and the refactor table behind the `Decision:` notes |
| Main since the plan | T29.F04 (`mutation.body_per_unit_rate` default 0.1; `MutationConfig::disable_supply`, the one mutation-off operation; its `Deferred:` line hands the body genes' and masks' long-run readings to this goal-long run); T30.F20 (the input vocabulary in `contracts::inputs`); T28.F01 (128 sinks, `input-use-v6`, `neighborhood-coverage-v5`, `v3alpha20`, `GENOME_FORMAT` 14; the gate and goal epochs); T28.F02 (`contracts::Material` in the action log, barrier carry, dig and build, `v3alpha21`, Orchards boulder scatter; the tree is rebased onto it at `e7b50f368`) | The catalog indices, version identities, attribution control, deferred readings and references below; readings "Rebase onto main" |
| Write rules today | `runtime/vm.rs:161-176` (`slot_copy`, `commit_slots!`: committed at every exit but exhaustion), `:487-525` (store opcodes), `:589-628` (`opcode_base_cost`); `runtime/cgp/execute.rs:109-142, 239-265` (effects only in a visit that affords its pass); `runtime/cgp/effects.rs:67-163`; `runtime/types.rs:58-110` (`MeshSideOutputs`), `:198-226` (`MeshOutput`) | The commit and charging rules signal writes reuse |
| Catalogs | `genome/cgp/mod.rs:101-243` (`OutputSinkKind`, catalog map, `FIXED_SINK_COUNT` 128 on main); `genome/mod.rs:20-134` (`VmInstruction`); `mutation/vm/operators.rs:71-259` (sampler), `:330-420` (operand nudges); `mutation/graph/operators.rs:311` (surface pick over compute + sinks); `genome/cgp_mesh_annotations.rs:75-96`, `genome/mesh_annotations.rs:45-55` (`MeshWriteClass`) | Where the sink and opcode join |
| Perception | `contracts/inputs.rs:41-95` (`nearby_idx`, `FIELDS`), `:164-208` (facts, pairs); `sensors/static_inputs.rs:12-23` (`BodyView`); `creature/state.rs:126-136` (`sensed_body`); `sensors/reducers.rs:349-404` (`fill_nearby_banks`); `neighborhood/mutation_effects/contexts.rs:49-59` | The slot layout and how a neighbour's state reaches it |
| Creature and tick | `creature/state.rs:48-123` (record), `:193-235` (`new`), `:316-373` (`think*`); `simulation/tick.rs:477-560` (`run_cognition`), `:59-71` (memory decay, which signals do not take) | Where the held values live and are applied |
| Readers | `neighborhood/sensor_census.rs` (`sensor_use_census`, `ReferenceCensus`), `neighborhood/distributions.rs` (`shares`), `v3-cli/src/bench/tracking.rs:1105-1140` (`SensorCensus`), `v3-cli/src/bench/bundles.rs` (`bundles-v2`), `bench/census_pins.rs`, `bench/artifacts.rs` keep-list | Where the census and goal blocks are built |
| Transport | `runtime/trace/domain.rs:28-50, 132-165`; `v3-server/src/transport/sample_protocol.rs:101`, `http/creature.rs:55-95, 409`, `types.rs:5` (`v3alpha21` on main); `v3-lab/src/summary.rs` (`GENOME_FORMAT` 14 on main); `v3-telemetry/src/windows.rs` (`petri.nearby`) | Payload widths and versions |
| Pins | `tests/viability.rs` founder-only runs; every mutation-on pin (`tests/baseline_worlds.rs`, `tests/applied_trajectory.rs`, `mutation/**` tests, v3-cli deterministic fixtures, `bench/census_pins.rs`); `docs/progress/benchmark-series.json` (gate and goal-worlds epochs at T28.F01, goal-worlds-long at T26.F02, latest long run T29.F02) | The predeclared re-pins |
| Reference specs | `docs/reference/v3-sensor-spec.md` (§1 width, §5.4 layout), `v3-vm-isa-spec.md`, `v3-graph-backend-spec.md` (sink catalog), `v3-genome-spec.md`, `v3-mutation-spec.md` (opcode draw, pair case), `v3-tick-orchestration-spec.md` (application after the mesh), `v3-server-api-protocol-spec.md` (§2, payload) | Every sentence the layout, catalogs or timing change |

| # | Invariant |
| --- | --- |
| 1 | **Channels.** `contracts::brain_io::SIGNAL_CHANNEL_COUNT = 8` is the one count every reader uses. |
| 2 | **Held state.** `CreatureState` holds a private `signals: [f32; SIGNAL_CHANNEL_COUNT]` read through `signals()`. It is zero at construction for every birth, founder and child alike; nothing inherits, decays or rewrites it except applying the creature's own mesh output (invariant 6). |
| 3 | **Write surface.** `MeshSideOutputs` carries the tick's signal writes, per channel unwritten or a value, empty at tick start and kept across passes; the latest committed write to a channel wins. `MeshOutput.signal_writes` returns it. A channel no committed sink or opcode wrote this tick stays unwritten. |
| 4 | **Graph sinks.** `OutputSinkKind::WriteSignal(c)`, `c < 8`, is appended after the parameter sinks: catalog indices 128–135, `FIXED_SINK_COUNT` 136; every earlier index is unchanged. In a visit that reaches its effects, a wired sink writes its sanitized weighted sum to channel `c` (the applied value is that sum); an unwired sink and an unaffordable visit write nothing. A wired signal sink anchors liveness like every wired sink, its edges learn like a `WriteSlot` sink's, and it adds `MeshWriteClass::Signal`. |
| 5 | **VM opcode.** `VmInstruction::WriteSignal { channel: u8, src: u8 }` stages `sanitize_f32(regs[src])` for channel `channel % 8` in the dispatch's own copy, committed with the memory copy at every exit but energy exhaustion and discarded on exhaustion. Its `opcode_base_cost` entry is 0.12, `StoreSlotImm`'s. The sampler draws it as one of 40 opcodes (`channel` `gen_range(0..8)`, `src` over the registers), its operands mutate as `StoreSlotImm`'s do, and the memory-slot operators do not treat it as a slot instruction. It is an output instruction for VM liveness: `genome::analysis::vm_is_output_instruction` becomes an exhaustive match (R6), and a reachable `WriteSignal` adds `MeshWriteClass::Signal` as a wired signal sink does. |
| 6 | **Application.** After every mesh run in a tick, one `CreatureState` operation applies the run's after-mesh state (pending death cause, heading, mesh world reads and each written signal channel) for the plain, traced and budgeted modes alike. Executors that re-run a mesh to observe it (`observe_action_queue`, batteries, mutation effects) apply nothing. Traced and plain runs return equal `signal_writes`. |
| 7 | **Charging.** Signal writes are charged only through the existing per-visit graph cost and per-step VM cost and are subject to the same affordability rules; no ledger flow, death cause or action effort is added. |
| 8 | **Perception.** `nearby_idx`: `FIELDS_PER_SLOT` 18, `WIDTH` 72; fields 0–9 keep their value, normalization and order; `SIGNAL_0`..`SIGNAL_7` are fields 10–17, named `signal0`..`signal7` in `FIELDS`. `BodyView.signals` is the record's held values. Slot `k` field `10 + c` is the seen creature's `signals[c]` verbatim, with no normalization or clamp; an empty slot is all zeros. |
| 9 | **Timing.** Sensor assembly at tick `t` reads the values held after tick `t − 1`'s cognition: a write in tick `t` is first read by neighbours at `t + 1` and is read on every later tick until rewritten. A creature born in tick `t` reads as zeros at `t + 1`. |
| 10 | **Pairs and bundles.** The slot's fact list is derived as every field but `REL_X` and `REL_Y`, in layout order: 16 facts. A `DirectionPair` bundle on a slot has 12 direction members and 16 drive facts (28 member edges) and costs one unit (T25.F10); the founder (87 units) is unchanged. |
| 11 | **Contexts.** In `NEARBY_SLOT` the signal fields take `Signed`; `mutation_effects::VERSION` becomes `mutation-effects-v6` and `COVERAGE_VERSION` `neighborhood-coverage-v6` (main: v5 and v5). |
| 12 | **Transport.** `PerceptionSnapshot.nearby`, `PerceptionDebugSnapshot`, the server payload, `types/trace.ts` and the window attribute `petri.nearby` carry 72 values. `TickTrace.signal_writes` records the tick's committed writes per channel (`null` where unwritten). The creature detail gains `signals` (eight values, exclusion token `signals`). The server's `PROTOCOL_VERSION` becomes `v3alpha22` (main: `v3alpha21`, T28.F02) with a §2 history line, and the lab's `GENOME_FORMAT` becomes 15, so its load guard refuses every earlier format (1–14). `input_use::VERSION` becomes `input-use-v7`, since its `NearbyCreature` channel indices are remapped (slot `k` field `f` is `18k + f`). |
| 13 | **Frontend.** Types are regenerated; the inspector labels the sink `Signal[c]` and the opcode, whose resolved channel the server serves as `VmBrain.signal_channels` (program index → channel, from core's `VmInstruction::signal_channel()`) so the frontend holds no channel count, shows the eight held values in the creature inspector, and names slot fields from the regenerated `nearbyFields.json` (`formatInputRefWithSubIndex({World: "NearbyCreature"}, 28)` → `Nearest2.signal0`). |
| 14 | **Readers.** The genome reports, per reachable node, which channels it writes (a wired `WriteSignal(c)` sink, or a `WriteSignal` whose `channel % 8` is `c`). A `neighborhood` signals census reads it with the held values over the living population. `SimStats.signal_writes_by_channel: [u64; 8]` counts each applied channel write once per creature-tick. The goal summary keeps the `signals` block (`bench/artifacts.rs` keep-list) and `bench/census_pins.rs` pins it. |
| 15 | **Deferred-reading surfaces.** The bench `SensorCensus` world-input rows gain `read`, the count `sensor_use_census` gives the key (the definition `petri.tick.sensor_read` exports). The `bundles` block (`bundles-v3`) gains, per wiring, counts by source family (`NearbyCreature`, each area summary, each ring, memory): bundles, `genomic_nonzero`, members. Both new fields are optional on load, so a full report or summary written before F02 still loads, compares and converts, and its absence stays absent rather than becoming a default (`docs/benchmark-artifacts.md`). F02 adds no config key, so the config-digest `undo_*` chain in `crates/v3-cli/tests/bench_artifacts.rs` is unchanged; a report-shape replay beside it (`t27_f02_readings_stay_absent_in_a_report_that_predates_them`) removes `read`, `sources` (version back to `bundles-v2`) and the `signals` block, then loads, converts and compares, and the summary keeps each absent. |
| 16 | **Commits and pins.** Commit 1 lands refactors R1–R6 (Notes) with every pin, digest and deterministic block unchanged; a moved pin is a defect. Commit 2 lands the feature. The founder-only viability runs are unchanged, since the founder wires no signal sink and reads no `NearbyCreature`. Every mutation-on draw stream moves, through the sink pick (+8 sinks), the opcode draw (39 → 40) and the `NearbyCreature` width (40 → 72, so every sub-index draw over it and the slot bundle's member count); those pins, fixtures, census pins and deterministic blocks are re-pinned by artifact in commit 2 and again on each rebase whose main commits change behavior, and the series records `counter_definition_changes` entries for `input-use-v7`, `bundles-v3`, the `sensor_census` `read` field and the new `signals` block. A fixture seed chosen by a stated rule (lowest surviving seed, a seed span that covers a catalog) is re-chosen by that rule when the draws move; the rule itself is the pin. |

## Architecture

The feature touches `contracts` (the channel count, the `nearby_idx` layout
and pairs), `genome` (the sink catalog, the opcode, the opcode count and the
writer analysis), `mutation` (draws over the widened catalogs, no new policy),
`runtime` (the write surface and `MeshOutput`), `creature` (the held values
and the after-mesh operation), `sensors` (`BodyView`, the reducer),
`simulation` (the cognition loop calls the creature operation; the counter),
readers (`neighborhood`: signals census, sensor census `read`, bundle sources)
and the outer crates (bench, server, telemetry, frontend). Section 5 lists no
debt, so none is paid or extended. No boundary changes: section 4 already
places signals in the creature record's world-facing state and leaves their
timing to this row, so `docs/architecture.md` is not edited. Shared rules
reused, with their owners: the dispatch commit rule (`runtime/vm.rs`
`commit_slots!`; the graph's effects-only-when-affordable path in
`runtime/cgp/execute.rs`), applied to signals rather than restated; the sink
catalog map (`genome/cgp/mod.rs` `catalog_index` / `at_catalog_index`), read
by the effects pass, the annotations and the surface pick; the opcode catalog
(`genome::VmInstruction`, whose count the sampler reads after R3); the slot
layout (`contracts::nearby_idx`), read by the reducer, the contexts and the
fixtures; and one sensor-use definition (`neighborhood::sensor_census`), which
both the bench and telemetry read. Sensors get the signals through
`BodyView`, never the record.

## Telemetry

No configuration value or switch exists: signals are always on.

| Signal | Kind | Source | Context carried |
| --- | --- | --- | --- |
| `petri.run.signal_writes` | counter (Sum) by `petri.signal_channel` (`0`–`7`), in `always_names` | `SimStats.signal_writes_by_channel`, applied writes | `petri.run_id` |
| goal summary `signals` block (`signals-v1`), per sample, retained like `shares` | per-world block | the signals census: per channel `writers`, `nonzero` (`\|value\| > 1e-3`), `mean`, `variance` over living creatures; run `writes` by channel | zero included; absent at extinction |
| goal summary `input_use` rows, `NearbyCreature` channels `18k + 10`..`18k + 17` | existing block | declared, connected, executed and causal parents over signal channels | a row absent from an evaluated cohort is zero use for it |
| bench `sensor_census.world_inputs[].read`; `bundles` block by source family | existing blocks, widened | invariant 15 | `bundles-v3` |
| creature detail `signals`; `TickTrace.signal_writes`; window span `petri.nearby` | records and spans | the held values; the committed writes; the perception snapshot | protocol `v3alpha22`; 72 doubles |

## Verification Plan

**Question.** F02 claims that a committed signal write by a graph sink or VM
opcode is held on the writer and read verbatim by each neighbour's slot one
tick later and until rewritten, at no cost beyond today's compute charges,
with the founder economy unchanged. A failing write-to-read fixture, a write
from an exhausted dispatch or unaffordable visit that lands, a traced/plain
mismatch, a moved founder-only viability run, or a summary whose `nonzero`
count is positive while its run's `writes` are zero shows it wrong. Use counts
are readings, zero included, and cannot.

| Check | Declared | Reason |
| --- | --- | --- |
| Benchmark profiles | `gate + goal + goal-long`, viability first (`cargo test -p v3-core --test viability` before the gate) | The track names F02 "viability first, gate + goal + goal-long" and the track's one goal-long carrier: the gate reads the wider perception's tick cost, the goal reads the 2,000-tick integration in the three worlds, and the goal-long carries every deferred long-run reading. |
| Slow tests (`make rust-test-slow`) | `run` | `crates/v3-lab` changes (`GENOME_FORMAT`, its readings over the widened catalogs). |

Main gained T29.F04, T30.F20 and T28.F01 after the first closure run, and
T29.F04 and T28.F01 change simulation behavior, so every declared check
runs again on the rebased tree: viability, `make check`, the slow tier, gate, goal and
goal-long (user, 2026-11-02, Notes). The tree is rebased onto main
`e7b50f368` (T28.F02), which changes simulation behavior, so viability,
`make check`, the slow tier, gate and goal run again on it; goal-long does
not (Notes). A severe level is attributed with a
mutation-off control at the gate's parameters: the sweep profile with the
overlay `MutationConfig::disable_supply` resolves to (`per_unit_rate` and
`body_per_unit_rate` both 0), run on this tree and on main.

## Implementation Tasks

- [x] Commit 1, refactors R1–R6 (Notes), every pin unchanged (`8ea3b8609`).
- [x] Channel count, held state, write surface and `MeshOutput` (invariants 1–3).
- [x] `WriteSignal` sinks and opcode with staging, cost and draws (4, 5, 7).
- [x] After-mesh application and traced/plain parity (6).
- [x] `NearbyCreature` signal fields, `BodyView`, pairs, contexts (8–11).
- [x] Transport, versions and frontend (12, 13).
- [x] Writer analysis, signals census, counter, metric family, goal `signals` block, sensor census `read`, bundle sources (14, 15, Telemetry).
- [x] Reference specs; predeclared re-pins (16). Reference specs, test pins, fixtures and census pins are re-pinned on the tree rebased onto main `7f812bf5e` and again on the tree rebased onto `e7b50f368` (T28.F02, `8dc53fbc0`); the four `counter_definition_changes` entries are recorded (user-accepted).
- [ ] Re-verify on the rebased tree (Verification Plan); the epochs move to this feature's summaries only in the closing commit (readings dispositioned by the user, 2026-11-03).

## Verification

- [ ] Focused tests -> `make check` on the rebased tree (pending; exit 0 at 3950d16b1 before the rebase; on the tree rebased onto `e7b50f368`, v3-core, v3-cli, v3-server, v3-telemetry and v3-lab tests pass except `v3-cli` `tests/bench.rs` `gate_profile_has_no_severe_regression_against_series_references`, which fails on `decided_passes` 0.000021 against the zero T28.F01 epoch until the closing commit re-pins the gate epoch, as the user accepted on 2026-11-03):
  write-to-read `simulation/tick/tests/signals.rs` (`a_written_signal_is_read_by_the_neighbour_from_the_next_tick_and_held`: read at `t + 1`, the writer skips later writes and the value stays held with the write count unchanged, unwritten channel 0);
  VM commit, wrap (agreeing with `VmInstruction::signal_channel`), last-write, exhaustion discard after the write executes, and cost in `runtime/tests/vm_io_memory.rs`;
  VM write class `classifies_a_live_write_signal_as_a_signal_write` in `genome/mesh_annotations.rs`;
  graph sink and unaffordable visit in `runtime/cgp/f04_tests.rs`;
  traced/plain parity proptest `plain_and_traced_runs_return_equal_signal_writes` in `runtime/mesh.rs`;
  layout, catalog-map and opcode-count pins in `contracts/inputs.rs`, `genome/cgp/mod.rs`, `genome/mod.rs` and `VM_OPCODE_COUNT` against the variant names in `v3-server` `mirrors_serialize_as_the_core_types_do`;
  inspector channel `a_vm_brain_carries_the_channel_each_signal_write_writes` (`v3-server` `transport/brain.rs`) and the frontend `signalLabels.test.ts` and `NodeBackendDetail.test.tsx`;
  pre-F02 report absence `t27_f02_readings_stay_absent_in_a_report_that_predates_them` (`v3-cli` `tests/bench_artifacts.rs`, step `undo_t27_f02`);
  census in `neighborhood/signals.rs`; counter family `petri.run.signal_writes` in `v3-telemetry` `metrics/tests.rs`.
- [x] Viability first: `cargo test -p v3-core --test viability` on the tree rebased onto `e7b50f368`: 30 passed (2026-11-03).
- [ ] Slow tier: `make rust-test-slow` on the rebased tree (pending).
- [ ] Gate and goal on the tree rebased onto `e7b50f368` (goal-long stays at `4b8aa9f30`, Notes): summaries at `docs/progress/features/t27-f02.json`, `t27-f02-goal.json`, `t27-f02-goal-long.json`; raw hash, byte count and verification time checked; series entries point to them; no full report staged (gate and goal measured 2026-11-03, both severe and accepted by the user with goal-long's, Performance; series entries and epochs move in the closing commit).

## Performance and Goal Impact

**Predeclaration — written before the run.** Natural analog: song, scent
and display, a state a creature broadcasts that its neighbours perceive;
the mechanism reaches creatures through the brain's sinks and opcode and
their neighbours' perception, with no world change and no constant. Compute:
eight more empty-sink checks per graph visit, 32 more floats per assembled
`NearbyCreature` perception and body view, one eight-channel application per
creature-tick. References, re-declared on 2026-11-02 for the tree rebased
onto main `7f812bf5e` and unchanged on `e7b50f368`: the gate epoch `t28-f01-carrying-and-food-caching.json`,
the goal-worlds epoch `t28-f01-carrying-and-food-caching-goal.json`, and the
goal-worlds-long epoch `t26-f02-evolvable-energy-reserves-goal-long.json`
with `t29-f02-body-genes-goal-long.json` the latest long run. Under the
standard baseline contract signals are a creature-authored pressure with no
setting in any world: always on in Orchards, Canyon and Confluence, with no
recipe change; the write-to-read fixture shows the path and each world's
`signals` block reports occurrences, zero included. The gate and goal epochs
are re-pinned in the closing commit, because every mutation-on draw stream
moves (invariant 16); a severe level's re-pin, and any goal-long epoch move,
follows the user's decision on that level. The pre-rebase runs and their
acceptances are superseded and do not carry over (readings).

| Reading | Expected | A different reading says |
| --- | --- | --- |
| Founder-only viability runs | identical to main | a defect: the founder neither writes nor reads a signal |
| Gate wall-clock and per-creature-tick counters, against T28.F01 | within the ordinary thresholds for `actions_applied`, `passes` and `births`; `mesh_hops`, `vm_steps`, `graph_relax_iters`, `plasticity_updates` and `pass_cap_hits` may move by the widened draws in either direction (the epoch's `vm_steps` is seed 11's lineage); `decided_passes` is 0 in the epoch, so any decided pass reads severe against a zero reference | a severe level: attribute with the mutation-off control; a counter that moves against main under that control, or cost beyond the widened perception and catalogs, is a defect |
| 2,000-tick persistence and counters, three worlds, against T28.F01 | an observation: the founding economy is unchanged and the evolving population runs on wider catalogs; all three worlds persist; counters carry no predeclared direction, since reshuffled lineages moved T28.F01's own goal by up to ±190 % per seed; a difference is attributed per seed (draw widening, `signals` and `input_use` readings) | an extinction or a severe level: attribute it; a severe level goes to the user |
| 40,000-tick persistence and counters, against T26.F02 and T29.F02 | all three worlds persist; the comparison spans T29.F03, T29.F04, T28.F01 and this feature after T29.F02 (and T29.F02 itself against T26.F02), with no long run between, and the superseded run was already severe on `vm_steps`, `plasticity_updates` and `decided_passes` against T26.F02 and on `vm_steps` and `decided_passes` against T29.F02, so severe levels are expected there; the stored runs cannot separate this feature's share, so they are not justified in advance as its cost | each severe level goes to the user: accept and re-pin, a merge-base goal-long attribution run, or remediation |
| `signals` block | `writers` above zero in at least one world (about 8 of every 136 sink picks land on a signal sink), `variance` above zero where writers persist, no direction for any mean; signal-channel `input_use` causal parents near zero | `nonzero` above zero with run `writes` zero: a defect |
| `petri.run.signal_writes` | equals the summary's run `writes` per channel | a mismatch: a defect |

The goal-long run reports each deferred reading per world, zero included,
and the readings file names every feature closed since the spec that
deferred it:

| Reading | Deferred by | Block |
| --- | --- | --- |
| Bundle bloat: bundles per creature, members, `own_nonzero`, unreachable bundles, beside genome size, compute and energy | T25.F10, T25.F11 | `bundles`, `cognition`, `energy_flows` |
| `sensor_read` beside `sensor_wired`; the by-family pair read | T25.F11 (intent audit gaps 3–4) | `sensor_census` `read`; `bundles` by source family |
| Selection of learning policies, slots and `credits` | T25.F12 | `bundles.learning` |
| Recruitment, groups, detached members, plastic edges, learned scales, decay `ρ` | T25.F05–F09, through T25.F11 and T25.F12 (track Notes) | the two rows above |
| Colour use | T27.F01 | `input_use` colour rows, `OwnRed`/`OwnGreen`/`OwnBlue` |
| Giving, stealing, share distributions | T27.F03 | `giving`, `predation`, `shares` |
| Body genes and memory masks at `body_per_unit_rate` 0.1: `distinct_colours`, `founder_colour_fraction`, `rgb_spread`, `rgb_distance_from_founder`, `distinct_kin_tags`, kin Hamming within and across clades, both masks' bit frequencies; no direction | T29.F03, T29.F04 | `body` |
| Signal writers, variance and reads | this feature | `signals`, `input_use` |

**Measured verdict (gate and goal on the tree rebased onto `e7b50f368`, head 2b1718c13, 2026-11-03; goal-long on `7f812bf5e`, head 4b8aa9f30; every severe level accepted and re-pinned by the user, 2026-11-03).** The goal-long row is T27's long-run record and is not rerun (user, 2026-11-03).

| Profile | Command | CLI exit / make exit | severe | Threshold verdict | Report |
| --- | --- | --- | --- | --- | --- |
| Viability | `cargo test -p v3-core --test viability` | 0 / 0 | n/a | 30 passed | n/a |
| Gate | `make bench PROFILE=gate FEATURE=t27-f02` | 3 / 2 | true (T28.F01 epoch and T28.F02 alike) | severe `decided_passes` 0.000021 against 0 (3 of 144,726 creature-ticks, seed 11); `plasticity_updates` +17.64 % flag; the rest ok | `.bench-artifacts/t27-f02/gate.json` (sha256 `16466baa…`, 195,504 bytes) |
| Goal | `make bench PROFILE=goal FEATURE=t27-f02` | 3 / 2 | true against the T28.F01 epoch, false against T28.F02 | severe `pass_cap_hits` 0.004228 against 0.002808 (+50.57 %; Orchards 0.003100 vs 0.002795, Canyon 0.001417 vs 0.001133, Confluence 0.006904 vs 0.003254); `decided_passes` -65.54 % ok; against T28.F02 flags on `mesh_hops`, `vm_steps`, `actions_applied`, `pass_cap_hits`; all three worlds persist (Canyon minimum 2) | `.bench-artifacts/t27-f02/goal.json` (sha256 `992e4081…`, 7,896,052 bytes) |
| Goal-long | `make bench PROFILE=goal-long FEATURE=t27-f02` | 3 / 2 | true against T26.F02, false against T29.F02 | severe `plasticity_updates` +120.46 % against T26.F02; `births` and `decided_passes` flag; all three worlds persist | `.bench-artifacts/t27-f02/goal-long.json` |
| Mutation-off control | sweep with the gate's parameters and `per_unit_rate`, `body_per_unit_rate` 0 | 0 / 0 | n/a | this tree identical to main `7f812bf5e` on every counter; `decided_passes` 0 | scratchpad, readings |

Dispositions (user, 2026-11-03: gate and goal "Accept and re-pin", goal-long
"Accept, re-pin long epoch"):

- Gate, accepted: `decided_passes` (3 of 144,726 creature-ticks, seed 11,
  against a zero epoch) and the `plasticity_updates` flag come from the
  widened mutation draws and the learnable signal-sink edges: mesh
  termination code is unchanged, the predeclaration anticipated a
  zero-reference severe level, and the mutation-off control matched main.
- Goal, accepted: `pass_cap_hits` +50.57 % against T28.F01 (+47.47 %, not
  severe, against T28.F02) is concentrated in Confluence's reshuffled lineage
  under the widened catalogs, with near-zero live signal use there, so it is
  lineage variation, not a signal-mechanism cost.
- Goal-long, accepted: `plasticity_updates` +120.46 % against T26.F02 (not
  severe against T29.F02) spans T29.F02–F04, T28.F01 and this feature with no
  long run between, as predeclared, and this feature's share cannot be separated;
  the run is at `4b8aa9f30` and predates T28.F02.
- Observation: Canyon's founder die-off by tick 200 occurs in every reference
  (T28.F01 minimum 14, T28.F02 10); this seed's deeper trough (2 at tick 300)
  recovers to 1,938, and the founder economy is unchanged.
- Predeclaration error: the "near zero" signal-channel `input_use`
  expectation applied only to the selected cohort, which holds it (1 of 32 in
  Confluence); the drift cohort's causal stage measures sensitivity to
  authored nonzero signal inputs (invariant 11), so its 102–174 counts are
  expected.
- Epochs: the closing commit moves the gate, goal and goal-long
  epochs to `t27-f02.json`, `t27-f02-goal.json` and
  `t27-f02-goal-long.json`.

- Summaries (rewritten by the re-run): [gate](../../progress/features/t27-f02.json),
  [goal](../../progress/features/t27-f02-goal.json),
  [goal-long](../../progress/features/t27-f02-goal-long.json).
- Full readings: [`docs/progress/readings/t27-f02.md`](../../progress/readings/t27-f02.md).

## Success Criteria

- [ ] A creature writes eight held channels through graph sinks and a VM opcode, at no cost of their own, and its neighbours read them per slot one tick later; no channel carries a meaning.
- [ ] Signals operate in all three goal worlds, and the goal and goal-long readings report per-channel wiring, variance and use, zero included.
- [ ] The goal-long run reports every deferred reading listed above.

## Notes for AI Agents

- Decision: the spec owner ran as Opus at effort high in place of its Fable definition (user usage override, 2026-11-01).
- Cost: `/usage` totals not collected; 3 implementer passes (build, self-review, remediation) with 2, 2 and 2 advisor consults; 3 spec-owner resumes after Plan; 2 Codex challenge rounds, final `ready`; final review lens1 3 P1 + 2 P2, lens2 1 P1, lens3 1 P3, all remediated in one pass; goal profile rerun once after a host crash killed the first attempt before it wrote a report; after the rebase onto main `7f812bf5e`, 1 read-only Codex design review and 1 spec-owner resume, no challenge round (readings); the rebase onto `e7b50f368` took 1 implementer pass with 2 advisor consults.
- Decision: signals carry no energy charge of their own and no other mechanism, no sustain cost, decay or special range (user, 2026-10-21); no cost from prior art is reintroduced.
- Decision: signals are not inherited and start at zero at every birth; they do not join T29.F03's payload (T27 Notes; T29 Notes leave it to T27).
- Decision: re-review after the rebase (user, 2026-11-02, verbatim): "I feel like there have been enough changes since this feature was supposed to merge that we should do a fresh independent review to see if there is anything that should be adjusted beyond just merge conflict resolution." The review found no design flaw and four stale premises, corrected in this spec (readings "Rebase onto main").
- Decision: profiles after the rebase onto T28.F02 (user, 2026-11-03): gate + goal rerun; the 2026-11-02/03 goal-long reading at 4b8aa9f30 stays as T27's long-run record and predates T28.F02.
- Decision: profiles to rerun (user, 2026-11-02, verbatim): "You can skip goal-long", then "I changed my mind, let's include goal long". Gate, goal and goal-long all rerun on the rebased tree.
- Decision: severe levels on the tree rebased onto `e7b50f368` (user, 2026-11-03, verbatim): gate and goal "Accept and re-pin (Recommended)"; goal-long "Accept, re-pin long epoch (Recommended)". Reasons: Performance "Dispositions".
- Decision: the pre-rebase acceptances ("I accept the decided_passes reading and re-pin."; "Accept and re-pin") covered readings the rebase supersedes and do not carry over; every severe level of the re-run goes to the user.
- Decision: re-picking the real-run-path seed (184 → 374) and widening the vote-sink coverage span (16,384 → 65,536 seeds) re-apply each fixture's stated rule to the moved draws (invariant 16), not a requirement change (readings).
- Decision: audit rows R1–R6 in the readings file are in-feature: one after-mesh creature operation (R1), one write-surface argument to the graph effects pass (R2), an opcode count declared beside `VmInstruction` (R3), the slot fact list derived from the layout (R4), exhaustive inspector opcode labels and sink descriptions (R5), and an exhaustive VM output predicate (R6).
