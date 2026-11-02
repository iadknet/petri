# T30.F20 — One Input Vocabulary

**Status**: Complete
**Last updated**: 2026-11-02
**Feature**: T30.F20
**Track**: [T30 — Core Boundaries](../../roadmaps/t30-core-boundaries.md)

## Goal

A creature senses, mutates and is read exactly as today, and every brain input
family is declared once, as one row of a `contracts` vocabulary. The mutation
sampler's buckets, the readers' input-use families, the census's decision keys,
the lab's family sets, the server's wire input keys and the inspector's input
labels are derived from that row or fail to compile without it, so a new input
(T28.F01's four carried-slot keys first) is its reference variant plus one
vocabulary row, and no list can drift from another. This pays debt G30.

## Non-Goals

- No simulation, sampling, census or reading change: no new input, no weight
  change, no draw-order change, no `input-use` version bump.
- No change to `InputReference` or its sub-enums (`WorldInputKey`,
  `StaticIntrospectionKey`, `DynamicIntrospectionKey`), their serde form, or
  the sensor shape rules (`compound_width`, `is_neighbor_ring`,
  `direction_pairs`, `PerceptionRequirements::of_key`, `SensorDescriptor`).
- No change to the read classifications `MeshReadClass`,
  `MutationAddedNodeInputClass` or the wire `InputFamily`. They are semantic
  classifications, not catalog membership: they match introspection and
  decision references by top-level variant, so a new static or dynamic key
  needs no edit there, and the first two classify each `WorldInputKey`
  variant, a choice a new world key makes on purpose.
- No change to the inspector's sub-value presentation (ring directions, area
  fields, nearby slots, queue and outcome fields, colours) beyond A5's ring
  fixture.
- T28.F01's carried-slot keys are not added here.

## Inputs and Invariants

Inputs: the T30 row and its Notes entry for F20 (user ruling 2026-11-02 on
T28.F01's round-1 `step-back:`, "Prerequisite row first"; the
[design review](../../progress/readings/t30-f20-design-review.md)), T28.F01's
audit row A8 and R1-SB1/R2-1 ([readings](../../progress/readings/t28-f01.md)),
G30 in `docs/architecture.md`, the in-repo one-list pattern `death_causes!`
(`ledger/mod.rs:7`) and the frontend fixture pins in `contracts/inputs.rs`
(`the_frontend_fixture_equals_the_declared_pairs`), on `b8849ad32`. The
preparatory audit A1–A8 is in the [readings](../../progress/readings/t30-f20.md).

| # | Invariant |
| --- | --- |
| 1 | **One declaration.** `contracts` declares `InputKey`, one variant per input family (22 today: one per `WorldInputKey`, `StaticIntrospectionKey` and `DynamicIntrospectionKey` variant, `UpstreamSlot`, `UpstreamBus`, `ActionQueue`, `ActionVotes`, `PreviousPassVotes`, `CommitCounts`, `PreviousOutcome`), as one row each in one list, the way `death_causes!` generates `DeathCause`. The row order is the catalog order, today's `INPUT_BUCKETS` order with repeats collapsed; the enum's `Ord` is that order. From the list come `InputKey::ALL`, `name()` (the variant name), the key's shape (fixed, food-typed, upstream slot) and its reference for a food type or slot. No second list of keys, names or shapes exists in any crate or the frontend. |
| 2 | **Compiler-forced coverage.** `InputKey::of(&InputReference)` is an exhaustive match with no wildcard arm, so a new reference variant does not compile without a vocabulary row; a test checks `of` inverts the key's reference for every key in `ALL` at food types 0 and 1 and slots 0 and `OUTPUT_SLOT_COUNT - 1`. |
| 3 | **Sampler derived, draws identical.** `mutation` owns the draw weight, a rule over `InputKey` with default 1 and the two exceptions `NearbyCreature` 3 and `UpstreamSlot` 7, so a new key needs no mutation edit. The bucket table is built from `InputKey::ALL` in catalog order, expanded by weight, once (compile time or a static), never per draw; it equals today's 30 rows. The key draw stays `gen_range(0..BUCKET_COUNT)` with `BUCKET_COUNT: u8 == 30`, a food-typed bucket draws its type only when the world has more than one, an upstream bucket draws its slot; `bucket_references` and `input_reference_universe` keep today's order. `FoodFamily` and the hand `INPUT_BUCKETS` rows are deleted. The existing sampler tests (index-by-index draws, draw counts, sampler/universe agreement, table order) stay and pass unchanged in what they assert. |
| 4 | **Readers' families derived.** `input_use::Family` is a vocabulary key with its food type for the food-typed keys, plus the two shared-memory banks after every key; it has no per-key variant or arm. Its `Ord` equals today's (catalog order, then food type, then `SharedMemory`, `SharedMemoryPrevious`), `label()` returns today's strings (`FoodHere:1`, `AgeTicks`, `SharedMemoryPrevious`), and `Family::of`, `world_key`, `addressed` and `Declaration` behave as today. `input_use::VERSION` stays `input-use-v5`. |
| 5 | **Names from the vocabulary.** `WorldInputKey::family_name` and `as_key`, `DecisionInputKey::as_key` and `Family::label` take names from `InputKey::name`; `WorldInputKey::universe` is built from the vocabulary's world keys. `DecisionInputKey` keeps its five members and order (the census's decision-state classification) and maps each to its `InputKey`. Every exported key string is unchanged. |
| 6 | **Lab derived.** `v3-lab` `census_covers` and `decision_family` read the vocabulary and `DecisionInputKey`; `relevant_family` names vocabulary keys and `relevant_family_labels` builds `FoodHere(*)`-style labels from `name()`. Lab outputs are unchanged. |
| 7 | **Wire derived, server-owned.** `v3-server`'s `InputKey` stays a server type with `ts-rs`'s derive, its variants generated from invariant 1's list (an exported callback macro, or an equivalent that keeps no server-side key list), and `InputRef::from` takes the key from `InputKey::of` with no arm per key. The JSON of every `InputRef` is unchanged. `InputKey.ts` has the same 22 members, listed in catalog order (a TS union is unordered; the one declaration fixes the order); the generated-types test passes after regeneration and every other generated file is unchanged. |
| 8 | **One frontend label map.** `inputRefUtils.ts` holds one whole-input label and description map typed `Record<InputKey, …>`, replacing `RING_LABELS`, `SENSOR_LABELS`, `SENSOR_DESCRIPTIONS`, `SCALAR_LABELS` and `STRING_REFS` and their `?? ref.key` fallbacks, so `tsc -b` (`make frontend-build`) fails on an unlabeled or unknown key. Every label and description the inspector shows is unchanged (the existing `inputRefUtils.test.ts` cases pass). `isRingSensor` reads a `ringSensors.json` fixture that a `contracts` test pins to `is_neighbor_ring` over the world universe, as `directionPairs.json` is pinned. |
| 9 | **No behavior change.** Every pin in `census_pins.rs`, every `deterministic` block, every `input-use` reading, every lab output and every proptest assertion is identical to `b8849ad32`'s; a moved pin is a defect, never a re-pin. |

## Architecture

The vocabulary is shared vocabulary that section 3 gives to `contracts`, the
owner of "the brain I/O catalog"; the plan commit names the input key
vocabulary in that row of `docs/architecture.md`. `mutation` keeps the sampling policy (rule 4): it
reads the catalog's membership and order and owns the weights. Readers
(`neighborhood/input_use`), the genome's sensor analysis (`DecisionInputKey`),
`v3-lab`, `v3-server` and the frontend stop restating the key list and read
the owner's declaration; no import crosses the section 3 order (mutation,
genome and readers already import `contracts`). The server's wire type stays
server-owned (section 2: no core struct on the wire beyond the listed ones):
its variants are generated from the core list, its TS generated from it, and
the frontend's label map is typed by that generated union. The feature pays
G30 and the closure deletes its line; it changes no boundary.

## Telemetry

Not applicable: the feature adds no signal, counter or configuration value,
and every exported key string (telemetry labels, bench keys, wire keys) is
unchanged (invariants 5 and 9).

## Verification Plan

**Question.** F20 claims the input vocabulary is declared once with no
behavior change; a gate `deterministic` block or work counter that differs
from the epoch, a moved pin, a changed `input-use` reading or lab output, or a
compute regression from the derived bucket table would show it wrong.

| Check | Declared | Reason |
| --- | --- | --- |
| Benchmark profiles | `gate` | The sampler's draw table and the readers' families are rebuilt, and the gate's deterministic blocks and work counters are the cheapest reading of a draw-stream or cost change; no population reading is in question. |
| Slow tests (`make rust-test-slow`) | `run` | The change edits `crates/v3-lab` (`readings.rs`, `ladder/track.rs`), whose end-to-end runs are in the slow tier. |

## Implementation Tasks

- [x] `contracts`: the `InputKey` list, `ALL`, `name`, shape, reference and
  `of` (invariants 1–2); `family_name`, `as_key` and `universe` read it
  (invariant 5, audit A7).
- [x] `mutation`: the weight rule and the derived bucket table; delete
  `FoodFamily` and the hand rows (invariant 3, audit A1).
- [x] Readers and genome: `Family` derived (invariant 4, A2);
  `DecisionInputKey` maps to its key and takes its names from it (invariant 5,
  A8).
- [x] `v3-lab`: derived `census_covers`, `decision_family`, `relevant_family`
  and labels (invariant 6, A6).
- [x] `v3-server`: generated wire `InputKey`, key conversion through
  `InputKey::of`; regenerate `InputKey.ts` (invariant 7, A3).
- [x] Frontend: one typed label map; `ringSensors.json` and its `contracts`
  pin; `isRingSensor` reads it (invariant 8, A4, A5).
- [x] Close: delete G30 from `docs/architecture.md` section 5.
- [x] Close: T30.F20's row checked, T28.F01's dependency then satisfied.

## Verification

- [x] Focused tests pass: viability first, then `cargo test` for `v3-core`,
      `v3-server`, `v3-lab` and `v3-cli`, and the frontend's `npm run test`,
      `build` and `lint` (no errors); after the final-review remediation,
      `v3-core`, `v3-lab`, `npm run test` and `lint` again. Counts in the [readings](../../progress/readings/t30-f20.md#build-verification).
- [x] `cargo fmt --all --check`, `make rust-clippy` and
      `cargo check --workspace --all-targets` clean.
- [x] Pins unchanged: `git diff b8849ad32 -- crates/v3-cli/src/bench/census_pins.rs`
      empty; `git diff --stat b8849ad32 -- frontend/src/types/generated`
      lists `InputKey.ts` alone (its 22 members in catalog order).
- [x] `make rust-test-slow` -> exit 0 at tested commit `29fa977cb`, in the readings.
- [x] Gate: summary at `docs/progress/features/t30-f20.json`, local raw
      hash and byte count checked, series entry points to it, no full
      report staged.

## Performance and Goal Impact

**Predeclaration — written before the run.** No mechanism is added. The
bucket table is built once and indexed by the same `u8` draw, so no compute
change is expected in either direction. The gate is compared against the
current epoch at the standard thresholds with no re-pin; every
`deterministic` block and all work counters are expected identical, a
differing block is a defect, and a compute regression past the threshold goes
to the spec owner, not to acceptance. No indicator can move; the goal profile
is not run (Verification Plan).

**Measured verdict.** Gate at `0dfbfd043`: matches the predeclaration. Every
`deterministic` block is identical to the epoch (t29-f04), all nine work
counters have 0.000000% delta (level ok), `severe=false`, wall clock 0.003021
ms/creature-tick against 0.002718 (+11.1%, level ok, below the severe
threshold). CLI exit 0 and outer `make bench` exit 0 (`bench-wait` wrapper, shell
`$?`). Raw 172,546 bytes, sha256
`a487b7d178fe1b1a70bd73fd6eba19d449f5565e5ec025a399828635d275243f`, local at
`.bench-artifacts/t30-f20/gate.json` (not staged); summary 41,618 bytes. No
goal profile run. Detail in the [readings](../../progress/readings/t30-f20.md#benchmark-gate).

- Summaries of the declared profiles: [gate](../../progress/features/t30-f20.json).
- Full readings: [`docs/progress/readings/t30-f20.md`](../../progress/readings/t30-f20.md).

## Success Criteria

- [x] Every input family is one row of the `contracts` vocabulary, and the
      sampler, readers, census, lab, wire and inspector labels derive from it
      or fail to build without it (invariants 1–8).
- [x] Every pin, deterministic block, reading and lab output equals
      `b8849ad32`'s (invariant 9), and the gate shows no cost change.
- [x] G30 is deleted from `docs/architecture.md`.

## Notes for AI Agents

- Decision: in-feature refactors A1–A8 of the [audit](../../progress/readings/t30-f20.md) are this feature's scope; each maps to an Implementation Task above.
- Decision: draw weights stay in `mutation` with default 1, so a new input draws at weight 1 unless its row-owning feature changes the rule (rule 4: mutation samples; contracts names).
- Decision: `Family::Input` wraps `InputFamily`, whose fields are private, so only `Family::key`, `Family::food` and `Family::of` build an input family and a food-typed key always carries its food type (final review P1, architecture §1.1); a `compile_fail,E0451` doctest pins the privacy, and the derived order and labels are unchanged.
- Decision: `INPUT_LABELS.UpstreamSlot.description` is the one bus-slot text; `busSlot` composes `Bus slot <n>: <description>` from it, so the rendered tooltip is unchanged (final review P3, the entry was never read).
- Cost: `/usage` totals not collected (user command, unattended run); implementer passes 3 (build, simplify, remediation) with advisor consults 2, 1, 2; spec-owner resumes after Plan 0; Codex challenge 2 rounds, final verdict `ready`; final review findings lens1 0, lens2 1 P1 (fixed), lens3 1 P3 (fixed).
