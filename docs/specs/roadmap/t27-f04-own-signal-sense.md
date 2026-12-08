# T27.F04 — Own Signal Sense

**Status**: Complete
**Last updated**: 2026-11-05
**Feature**: T27.F04
**Track**: [T27 — Social Signals and Exchange](../../roadmaps/t27-social-signals-and-exchange.md)

## Goal

Hearing one's own call: a creature senses the eight signal values it holds
through one self input, `OwnSignals`, whose channel `c` is its held
`signals[c]`, verbatim, snapshot at tick start. It reads the same value, on
the same tick, that each neighbour's `NearbyCreature` slot reads of it, so it
can keep, vary or answer its own broadcast without routing a copy through
memory. The goal reading reports the input's use per channel, zero included.

## Non-Goals

- Any cost, decay, range, normalization or config of its own (track Notes,
  as F02).
- A same-tick sense of the write a dispatch stages: a write in tick `t` is
  first read at `t + 1`, by writer and neighbours alike.
- A meaning, target behavior or pressure tuning; inheritance of signals.
- Own colour or energy scale in the server's sampled payload: the server
  selects what it sends, and F04 adds only the held signals.
- The 40,000-tick reading of own-signal use (Notes, `Deferred:`).

## Inputs and Invariants

| Input | Where | What it fixes |
| --- | --- | --- |
| Row and Notes | `docs/roadmaps/t27-social-signals-and-exchange.md` F04 row, criterion 5; Notes "F04 (user, 2026-11-03)" | Scope, the no-cost rule, the timing, the refactor the user declared, viability first, gate + goal |
| Held signals | [T27.F02](t27-f02-held-signals.md) invariants 2 (held state, zero at birth), 8 (`BodyView.signals`, slot fields 10–17 verbatim), 9 (timing), 16 (re-pin by artifact) | The values, their timing and the neighbour-side read F04 matches |
| Options and audit | [`docs/progress/readings/t27-f04.md`](../../progress/readings/t27-f04.md) | Why one compound reference (option B), and the refactor rows R1–R4 behind the `Decision:` notes |
| Vocabulary | `contracts/input_key.rs:17-50` (`input_keys!`, 26 keys); `contracts/inputs.rs:426-490` (`StaticIntrospectionKey`, `InputReference`), `:637-655` (`SensorDescriptor::of` widths) | Where the reference and its row join; everything derived from the vocabulary follows (T30.F20) |
| Snapshot and read | `sensors/static_inputs.rs:12-29` (`BodyView`), `:44-73` (`StaticInputs`), `:132-172` (`assemble_static_inputs`); `sensors/perception.rs:31-75` (`zeroed`, `SensorSnapshot`); `sensors/perception.rs:88-113` (`resolve_compound`, the world modulo); `runtime/inputs.rs:31-108` (`compound_at`, `resolve_input`; `ResolveCtx`'s one constructor is T30.F23's); its callers `runtime/vm.rs:385`, `runtime/cgp/sources.rs:27`, `runtime/traced_mesh.rs:209` | The tick-start copy, the bounded compound read `PreviousOutcome` uses, and the addressing R3 makes one |
| Classes | `genome/mesh_annotations.rs:217-243` (`classify_input_ref`); `mutation/types/mod.rs:235-258`; `v3-server/src/transport/genome_wire.rs:72-95` (`InputFamily`) | The read class and wire family |
| Draws | `mutation/sampling.rs:6-90` (`INPUT_BUCKETS`, 34 buckets) | The draw universe widens by one bucket |
| Readers | `neighborhood/input_use/catalog.rs:144-168` (`addressed`), `input_use/mod.rs:48-57` (`input-use-v7`), `:364` (`fold_cohort`, sparse rows); `neighborhood/sensor_census.rs:77-130` (world and decision keys only) | Where use is counted, and where it is not |
| Transport | `runtime/trace/domain.rs:28-50, 107-133`; `v3-server/src/transport/sample_protocol.rs:80-96`, `sample_assembler.rs:30-40`; `v3-server/src/types.rs:5` (`v3alpha23`); `frontend/src/components/inspector/inputRefUtils.ts`, `frontend/src/types/generated/` | Sampled trace, wire key and labels |
| Dependencies since F02 | T30.F21 (opcodes declared once; no opcode changes here), T30.F22 (one birth mutation step; untouched), T30.F23 (one dispatch context; no field added, the snapshot carries the values), T30.F24 (one visible-neighbour iterator; untouched) | The ground F04 builds on |
| Reference specs | `docs/reference/v3-sensor-spec.md` (self inputs, §1), `v3-mutation-spec.md` (bucket table near line 640), `v3-server-api-protocol-spec.md` (§2 history, execution-sampler `static_inputs`) | Every sentence the reference, table or payload changes |

| # | Invariant |
| --- | --- |
| 1 | **Reference.** `InputReference::OwnSignals` is a compound reference of width `SIGNAL_CHANNEL_COUNT` (8) in `SensorDescriptor::of`, `Plain` layout. Its vocabulary row `OwnSignals => [fixed OwnSignals]` follows `CarriedSlot3`: 27 keys, `INPUT_BUCKETS` 35, `OwnSignals` one bucket. |
| 2 | **Snapshot.** `StaticInputs.signals: [f32; SIGNAL_CHANNEL_COUNT]` is `BodyView.signals`, copied by `assemble_static_inputs` with no normalization or clamp. |
| 3 | **Read.** `resolve_input(OwnSignals, sub_idx)` is `local.signals[sub_idx]` below the width and 0.0 at or past it, as `PreviousOutcome`; it marks no world read. VM `ReadInput`, Graph edges and bundles, plain and traced runs read it through `resolve_input`. |
| 4 | **Timing.** Sensor assembly at tick `t` reads the values held after tick `t − 1`'s cognition. A creature's `OwnSignals` channel `c` at `t` equals what each neighbour's slot field `10 + c` reads of it at `t`; a write in `t` is first read at `t + 1`; a creature born in `t` reads zeros at `t + 1`. |
| 5 | **Classes.** `classify_input_ref` gives `Introspection`, and the mutation class derives from it (R2); the wire family is `Static`; `input_use` adds family `OwnSignals` with channels 0–7, and `VERSION` becomes `input-use-v8`. `OwnSignals` is not a `DecisionInputKey` and not a world key, so `sensor_census` and its `petri.tick.sensor_*` gauges, which cover world and decision keys, do not list it. |
| 5a | **One addressing rule (R3).** `runtime::inputs` owns `input_channel(reference, sub_idx, width) -> Option<u16>`, the channel a read addresses, `None` a constant 0.0: a width-1 reference channel 0; a world compound `sub_idx % width`; `UpstreamSlot(k)` channel `k` below `OUTPUT_SLOT_COUNT`; every other compound `sub_idx` below its width. `resolve_input` reads every compound at that channel (world compounds through a channel-indexed `SensorSnapshot` read in place of `resolve_compound`'s own modulo; `ActionQueue` at width `ACTION_QUEUE_ADDRESSES`, its live queue zero past its length), and `input_use::catalog::addressed` calls it with the `SensorDescriptor` width under its context and adds the family; no second policy or wildcard remains. |
| 6 | **No cost, founder unchanged.** No ledger flow, opcode cost, config key or rule is added. The founder reads no `OwnSignals`, so the founder-only viability runs are identical to main's. |
| 7 | **Transport.** `TickTrace.static_inputs` holds the `StaticInputs` the run read (R4). `StaticInputsSnapshotPayload.signals` carries the eight values (`static_inputs.signals`); the creature window exports no new attribute. `PROTOCOL_VERSION` becomes `v3alpha24` with a §2 history line, and the generated `InputKey.ts` and payload types are regenerated. The inspector labels a read by its channel with no hand-copied channel count. |
| 8 | **Refactors first.** Commit 1 lands R1–R4 with every pin, digest and `deterministic` block unchanged; a moved pin is a defect, except an `input_use` reading of an `UpstreamSlot(k)` at or past `OUTPUT_SLOT_COUNT`, which the census counted as a channel the brain never reads and R3 corrects to `OutOfWidth`, named in the commit. Commit 2 lands invariants 1–7. |
| 9 | **Pins.** The draw universe widens (34 → 35 buckets), which moves a pin exactly when its stream draws an input reference whose bucket index the widening shifts; a pin whose stream draws none, or whose draws land identically, holds and is not edited. Each moved pin (draw-stream tests, applied-trajectory digests, census pins in core, CLI, server and telemetry, fixture seeds chosen by a stated rule and re-chosen by it, `deterministic` blocks) is re-pinned by artifact in commit 2 with its cause named; the series records a `counter_definition_changes` entry for `input-use-v8`. `GENOME_FORMAT` (15) and the `mutation-effects` and coverage versions are unchanged: no stored genome's or context's meaning changes. |

## Architecture

F04 touches `contracts` (the reference, its vocabulary row and descriptor
width), `sensors` (the snapshot field, built from the `BodyView` the creature
record supplies, so sensors still read no creature), `runtime` (the read),
the genome's read classification, readers (`input_use`), and the outer
crates' trace payload, wire key and labels; every key
list derives from the vocabulary (T30.F20). Section 5 lists no debt and F04
pays none; no boundary changes and `docs/architecture.md` is not edited.
Shared rules it changes: the reference classification, owned by
`genome::mesh_annotations::classify_input_ref` and copied today in
`mutation/types/mod.rs:235`, which R2 makes derive from the owner; the
addressing of a read, owned by `runtime::inputs` and written today three
times (`resolve_input`, `SensorSnapshot::resolve_compound`'s modulo, and
`neighborhood::input_use::catalog::addressed` with a wildcard), which R3
makes one runtime operation the census calls (invariant 5a), so a reference
cannot be censused at a channel other than the one the brain reads. The
server keeps its own `StaticInputsSnapshotPayload` (section 2); only the
core mirror goes (R4).

## Telemetry

| Signal | Kind | Source | Context carried |
| --- | --- | --- | --- |
| `input_use` rows for `OwnSignals` channels 0–7 (`input-use-v8`) | goal summary reading | the input-use funnel over applied reads | no config; rows are sparse, so the readings report a channel absent from an evaluated cohort as zero and an unevaluated cohort as unavailable, as T27.F01's colour reading does |
| `static_inputs.signals` | sampled trace field | the snapshot the run read | the trace's own identity |

No counter, mechanism switch or config value is added.

## Verification Plan

**Question.** F04 claims a creature's `OwnSignals` channel `c` at tick `t`
reads exactly what its neighbours' slot field `10 + c` reads of it at `t`,
at no cost, with the founder economy unchanged. A fixture where the two reads
differ, a same-tick read of a staged write, a moved founder-only viability
run, a moved pin in commit 1 beyond invariant 8's named exception, or an
`input_use` channel other than the one `resolve_input` reads shows it
wrong. Use counts are readings, zero included, and cannot.

| Check | Declared | Reason |
| --- | --- | --- |
| Benchmark profiles | `gate + goal`, viability first (`cargo test -p v3-core --test viability` before the gate) | The track names F04 "viability first, gate + goal": the widened draw universe changes every mutation-on trajectory, so the gate reads its cost and the 2,000-tick goal reads persistence and the input's use in the three worlds; T27's goal-long carrier was F02. |
| Slow tests (`make rust-test-slow`) | `not run` | No `crates/v3-lab` change: the lab derives its families from the vocabulary and `GENOME_FORMAT` stays 15; an implementation that edits `crates/v3-lab` makes this `run`. |

## Implementation Tasks

- [x] Commit 1: R1 (`StaticInputs::zeroed`, `SensorSnapshot::zeroed`, all
      26 literals as struct updates), R2, R3, R4; pins as invariant 8
      (`c889c7cde`; no pin moved, no fixture reads an `UpstreamSlot` past
      the bus).
- [x] Commit 2: invariants 1–7, with a write-to-read fixture beside
      `simulation/tick/tests/signals.rs` covering invariant 4.
- [x] R1's frontend analog (R5): one `staticInputsPayload()` fixture in
      `frontend/src/test/fixtures.ts` holding the one full
      `StaticInputsSnapshotPayload` literal, and the eight hand-built
      literals in `stores/samplePlayback.test.ts` (2),
      `hooks/useSampleSessionResource.test.tsx`,
      `components/inspector/hooks/useInspectorSampler.test.ts`,
      `components/inspector/mesh/traceFocus.test.ts`,
      `components/inspector/UnifiedInspector.nodeView.test.tsx`,
      `components/inspector/VoteSurfaceBlock.test.tsx` and
      `components/inspector/SamplerBar.test.tsx` spread over it with only
      the fields each test sets; `npx tsc -b` passes (`a731adf3b`).
- [x] The reference specs named in Inputs, the regenerated frontend types
      and the inspector label (`1fbf24a7c`).
- [x] Re-pins of invariant 9 by artifact, each cause named in the commit.
- [x] Viability, then `gate` and `goal` (benchmark specialist), and this
      spec's Performance and Goal Impact verdict.

## Verification

- [x] `cargo test -p v3-core --test viability` -> 30 passed on commit 1
      and on commit 2's code.
- [x] Commit 1: `make check` with no pin edited but invariant 8's named
      exception, and a `v3-core` proptest that over every reference and
      `sub_idx` `addressed` reports `input_channel`'s channel and
      `resolve_input` reads 0.0 where it is `None` -> readings. The
      proptest passes; on commit 1 `cargo test --workspace` -> 31 suites,
      3303 passed, 0 failed, no pin edited; `make check` runs once on the
      final code (below).
- [x] Commit 2 focused tests (the invariant-4 fixture, vocabulary and
      bucket counts) -> test names in the readings. `cargo test
      --workspace --no-fail-fast` on commit 2's code before the re-pins
      failed only the pins invariant 9 names, the version literals and the
      bucket-index tests; after the re-pins `cargo test -p v3-core --lib`,
      `-p v3-core --test applied_trajectory`, `-p v3-cli --lib` and
      `-p v3-server` all pass (the second agreeing run); `cargo fmt --all
      --check`, `make rust-clippy`, `cargo check --workspace --all-targets`
      and `make clone-check` pass.
- [x] R5 (`a731adf3b`): in `frontend/`, `npx tsc -b` -> exit 0, `npx
      biome check src/` -> no errors (four pre-existing
      `noArrayIndexKey` warnings in config-panel files), `npx vitest run`
      -> 109 files, 715 tests passed.
- [x] Final-review test fixes (`7c0afabf7`):
      `own_signals_read_every_held_channel_verbatim`,
      `own_signals_read_zero_past_the_width`,
      `a_brain_reads_its_staged_write_through_own_signals_only_from_the_next_tick`
      and `every_read_class_converts_to_the_input_class_of_its_label` pass;
      `cargo test -p v3-core --lib` -> 2413 passed, 0 failed; `cargo fmt
      --all --check`, `make rust-clippy` and `cargo check --workspace
      --all-targets` pass.
- [x] `make check` -> exit 0 on the final code (tested commit `57213007c`, rebased onto main `0aba6027e`).
- [x] Gate and goal summaries at `docs/progress/features/t27-f04.json` and
      `t27-f04-goal.json`, raw hash and byte count checked, series entries
      point to them, no full report staged.

## Performance and Goal Impact

**Predeclaration — written before the run.** Natural analog: hearing one's
own call, the auditory feedback and corollary discharge by which an animal
senses its own broadcast; the mechanism reaches creatures through a self
input their brains read, with no world change and no constant. Compute: 32
more bytes copied per assembled `StaticInputs` and one more bucket in the
input draw; no measurable tick cost is expected. References: the gate epoch
`t27-f02.json` and the latest closed gate `t30-f22.json`; the goal-worlds
epoch `t27-f02-goal.json` and the latest closed
`t33-f03-sparse-sink-storage-goal.json`; ordinary thresholds. Under the
standard baseline contract F04 adds no pressure: the sense is on in Orchards,
Canyon and Confluence with no recipe change. The gate and goal epochs are
re-pinned in the closing commit when their `deterministic` blocks move with
the input draw (invariant 9); a severe level's re-pin follows the user's
decision on it.

| Reading | Expected | A different reading says |
| --- | --- | --- |
| Founder-only viability runs | identical to main | a defect |
| Mutation-off control (the sweep profile with the overlay `MutationConfig::disable_supply` resolves to), this tree against main | every `deterministic` block identical | a defect: without draws F04 changes nothing a run does |
| Gate counters per creature-tick, against both references | `actions_applied`, `passes` and `births` within thresholds; `mesh_hops`, `vm_steps`, `graph_relax_iters`, `plasticity_updates`, `pass_cap_hits` and `decided_passes` may move with the reshuffled lineages, in either direction | a severe level: attribute it with the mutation-off control; a cost beyond the draw reshuffle is a defect |
| 2,000-tick persistence and counters, three worlds | all three persist; counters carry no predeclared direction; differences attributed per seed | an extinction or severe level goes to the user |
| `OwnSignals` `input_use` rows | reported per world and cohort, an absent channel in an evaluated cohort as zero; connected above zero where mutation-on lineages persist (about 1 in 35 input draws), no direction for executed or causal use | a causal channel with no executed read (`consistency_violations`) above zero: a defect |

**Measured verdict.** Gate: CLI exit 0, outer exit 0, `severe=false` against
`t27-f02.json` and `t30-f26.json`, every counter `ok`. Goal: CLI exit 2, outer exit 2,
`severe=true` against `t27-f02-goal.json` and `t33-f01-goal.json`:
`plasticity_updates` +83.96% and `decided_passes` +769.93%; both `deterministic` blocks moved
from their epochs. All three worlds persist (final 6143, 2169, 4874). `OwnSignals`
`input_use`: connected above zero in the Orchards and Canyon drift and selected cohorts and in
the Confluence drift cohort (Orchards channel 0 causal in 5 drift and 3 selected parents), zero
in the Confluence selected cohort and every founder cohort; `consistency_violations` 0.
Founder viability 30/30. The mutation-off control (overlay `mutation.per_unit_rate` and `body_per_unit_rate` 0.0, the two fields `MutationConfig::disable_supply` zeroes) ran this tree against main 0aba6027e: the `deterministic` and `comparison` blocks of the two sweep summaries are identical (only identity, path and wall-clock fields differ), so no defect. The severe level is accepted by the user
(2026-11-05) and the gate and goal epochs are re-pinned to `t27-f04.json` and `t27-f04-goal.json`. Raw hashes, byte counts and exit sources are in the readings.


- Summaries of the declared profiles: [gate](../../progress/features/t27-f04.json),
  [goal](../../progress/features/t27-f04-goal.json).
- Full readings: [`docs/progress/readings/t27-f04.md`](../../progress/readings/t27-f04.md).

## Success Criteria

- [x] A creature reads its eight held signals through `OwnSignals`, the same
      values on the same tick its neighbours read of it (invariants 1–4).
- [x] The founder-only viability runs are identical; the gate and goal
      readings report `OwnSignals` use per channel, zero included.
- [x] R1–R4 landed in commit 1 with pins as invariant 8 states.

## Notes for AI Agents

- Decision: F04 exists because a creature should sense its own signals (user,
  2026-11-03: "This seems like something we should add a feature for. A
  creature should be able to sense its own signals."); it reverses F02's
  memory-copy non-goal.
- Decision: the shared empty-snapshot constructor is an in-feature refactor
  (user, 2026-11-04: "Yes, declare it"). It is R1 and covers every
  hand-built `StaticInputs` literal, 26 in 23 files, not the six modules the
  Notes counted; it is public because integration tests and the battery
  reader build snapshots too. Its frontend analog R5 (in-feature: the same
  hand-copied snapshot, which T28.F01 extended by hand in each of the eight
  test literals) is one `staticInputsPayload()` fixture in
  `frontend/src/test/fixtures.ts`.
- Decision: the goal severe (`plasticity_updates` +83.96%, `decided_passes` +769.93% per
  creature-tick; mutation-off control identical to main) is a lineage reshuffle from the widened
  input draw, accepted by the user on 2026-11-05 ("Accept and re-pin"); gate and goal epochs are
  re-pinned to T27.F04.
- Deferred: the 40,000-tick reading of `OwnSignals` use goes to the next
  goal-long carrier that reads T27's signals; T27 names none after F02.
- Cost: `/usage` totals not collected at closure (a user command); 3 implementer
  passes with 3, 2 and 2 advisor consults; 1 spec-owner resume after Plan;
  3 Codex challenge rounds, final verdict `ready`; final review lens1 2 P2,
  lens2 none, lens3 1 P3, all fixed in `7c0afabf7`.
