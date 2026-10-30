# T29.F03 — Heritable Memory Inheritance

**Status**: Complete
**Last updated**: 2026-10-29
**Feature**: T29.F03
**Track**: [T29 — Heredity](../../roadmaps/t29-heredity.md)

## Goal

Maternal effects whose strength is itself heritable (the row's natural
analog): two 16-bit body genes, a provisioning mask and an uptake mask, one
genome unit each, decide slot by slot which of the parent's 16 shared-memory
slots a child starts with. A slot passes when the parent's provisioning bit
and the child's uptake bit are both set; any other slot starts at zero, as a
founder's does. Each mask mutates by one bit flip per body event under the
one per-unit law. The founder sets every bit of both, grows from 85 to 87
units, `per_unit_rate` is re-pinned to `0.485 / 87` and the replication and
gestation anchors move to 87. The goal readings report both masks' bit
frequencies. Pays G6.

## Non-Goals

- Signals in the birth payload under their own masks (T27's decision).
- Continuous or partial transmission of a slot (a slot passes whole or starts at zero).
- Showing the masks in the inspector, on creature windows or as a metric gauge; the bench readings carry them.
- Changing memory's runtime semantics: slot count, decay, `prev_shared_memory`, VM and Graph reads and writes.
- Retuning the body step sizes or the rate law.
- A server-owned default config for the config panel (audit M2): F03 updates the copied values by hand (user, 2026-10-29).

## Inputs and Invariants

| Input | Where | What F03 takes from it |
| --- | --- | --- |
| Track row, criterion 3, Notes | `docs/roadmaps/t29-heredity.md` (F03 row; third criterion; "Decisions (user, 2026-10-22)"; "F02 predeclares its re-pins"; "F03 (user, 2026-10-22, after the architecture review)"; "Verification") | Two 16-bit masks, a slot passes when both bits are set, two body genes of one unit each, one bit flip per event, founder all-on, founder 87, rate re-pin keeping 0.485 per founder birth, anchors move with the founder, bit-frequency readings, viability first, gate + goal, slow tests run |
| Design note | `docs/strategy/heredity-architecture-2026-10-22.md` ("Decision (user, 2026-10-22)", "Objects and owners", "Mutation supply: one law", "The builder", "Consequences to accept") | Provisioning is the parent's body trait and uptake the child's; the payload carries the parent's memory; finalization consumes it by the child's genome; a provisioning mutation shows in the mutant's offspring, an uptake mutation in the mutant itself; all-on masks match today's behavior |
| T29.F01 | invariants 2, 9, 10 | `BirthPayload` (seeds and memory), conception at delivery, the one finalization and constructor |
| T29.F02 | invariants 1–8, 12, 13; the gate and goal epochs `docs/progress/benchmark-series.json` selects (its summaries) | `BodyGenome` and its edit API, per-chromosome supply, uniform gene pick, `Body.*` reporting, founder bodies and the 0.485 re-pin precedent, the body census and bench `body` block, the re-pin list and the GNU/Linux x86_64 viability method |
| Audit | [readings](../../progress/readings/t29-f03.md), rows M1–M2 | M1 in-feature; M2 accept by the user's decision (Notes) |
| Code | `genome/body.rs`, `mutation/body.rs`, `mutation/engine/mod.rs:22-45,180-230`, `creature/{birth.rs:150-225,founder.rs:15-60,state.rs:195-216}`, `config/simulation.rs:975-985`, `neighborhood/body_census.rs`, `contracts/mod.rs:32` (`SHARED_MEMORY_SLOTS = 16`), `v3-cli/src/bench/{body,capacity}.rs`, `v3-lab/src/summary.rs:35`, `v3-telemetry/src/metrics/tests.rs:30`, frontend `MutationSection.tsx:11-13`, `EnergyLifecycleSection.tsx:51`, `test/fixtures.ts:112` | What changes |
| Reference specs | `docs/reference/v3-{genome,mutation,reproduction,runtime-config,startup-seeding,server-api-protocol}-spec.md` | Sentences on memory inheritance, body genes, 85 units, `0.485 / 85` |

Research: maternal-effect models treat an offspring trait as set jointly by a
parental character and the offspring's own genotype (Kirkpatrick and Lande,
"The evolution of maternal characters", *Evolution* 43, 1989), and parental
provisioning and offspring uptake coevolve as two traits under joint
selection (Wolf and Brodie, "The coadaptation of parental and offspring
characters", *Evolution* 52, 1998). Two masks joined by AND are the
discrete, per-slot form of that two-locus model, chosen by the user over one
mask; a continuous transmission weight per slot was not chosen. No library
applies. Where provisioning acts: at capture (the parent acts at delivery,
the payload holds what is passed) or at finalization (the payload carries the
mask): capture keeps the payload "what the parent passes on" (F01) and lets
finalization read only the child's genome, as it does for seeds: chosen.

| # | Invariant |
| --- | --- |
| 1 | **Mask type.** `genome/body.rs` owns `MemoryMask`, a 16-bit per-slot mask: bit `i` is `shared_memory` slot `i`, with a compile-time assertion that `SHARED_MEMORY_SLOTS` equals its width. `MemoryMask::ALL` sets every bit; it reads a slot's bit, flips one bit, and filters a memory array (a slot keeps its value where the bit is set and is `0.0` elsewhere). Every 16-bit value is valid; serialized as its integer. `MemoryMasks { provisioning, uptake }` holds the two genes, with `MemoryMasks::FOUNDER` (both `ALL`, the user's founder rule) (M1). |
| 2 | **Body genes.** `BodyGene` gains `MemoryProvisioning` and `MemoryUptake` after `GiveShare`; `BodyGenome::UNITS` is 7. `BodyGenome::new` takes the masks as one `MemoryMasks` after the five existing genes; accessors read each mask and the pair; every constructor call passes masks explicitly. The body's one-gene replacements (`with_capacity`, `with_steal_share`, `with_give_share`, today `cfg(test)`) become public owner operations on a body value before birth, and the callers outside `v3-core` that rebuild a body field by field to change one gene (`v3-cli/src/bench/capacity.rs:120`, `v3-telemetry/src/metrics/tests.rs:30`) use them, so no caller copies the gene list (M1). `BodyEdit::MemoryProvisioning(bit)` and `BodyEdit::MemoryUptake(bit)` flip one bit in `0..16` and panic outside it, as the kin-tag flip does; `clamp` leaves the masks. Equality, `Debug` and serde (`deny_unknown_fields`) include both masks. |
| 3 | **Supply.** The body draw stays F02 invariant 3: `Binomial(BodyGenome::UNITS, rate)` events, each drawing its gene uniformly over `BodyGene::ALL` (now seven), then a mask gene draws its bit uniformly in `0..16`. Operators `Body.MemoryProvisioning` and `Body.MemoryUptake`, complexity-neutral, recorded as F02 invariant 4 records every body event. Instruments' founder counts follow from `BodyGenome::UNITS` (80 and 7); the one-event screen stays (1, 0). |
| 4 | **Inheritance.** `Zygote::conceive` captures the payload's memory as the parent's `shared_memory` filtered by the parent's own provisioning mask (its genome before this birth's mutation); `Zygote::finalize` gives the constructor the payload's memory filtered by the child's uptake mask (its mutated genome). So a newborn's slot `i` holds the parent's value exactly when both bits `i` are set, and `0.0` otherwise; a provisioning mutation shows in the mutant's children, an uptake mutation in the mutant itself. A founder's payload stays zeroed; `prev_shared_memory` and every other per-life state stay zeroed. A fixture's `with_payload` supplies an already captured payload and still passes through uptake. No other path builds a creature's memory. |
| 5 | **Founders and rate.** `founder_body` gives `MemoryMasks::FOUNDER`; the V3Alpha1 founder is 80 brain + 7 body = 87 units, the ForageFirst profiles 90. `FOUNDER_GENOME_SIZE_UNITS = 87`, pinned to the founder's `genome_size()`, is the replication and gestation anchor. `default_per_unit_rate()` is `0.485 / 87`, the config test pins rate × founder size = 0.485, and the frontend reset value, its fixture and the founder-size tooltips follow (M2). With all-on masks every slot passes, today's behavior; pins move only through the two units and the draws they add. |
| 6 | **Readings.** The body census adds `memory_provisioning_bit_frequency` and `memory_uptake_bit_frequency`: for each of the 16 bits, the share of living creatures whose mask has it set. The bench goal sample `body` block formats both arrays under those names (`null` at extinction, as the block is). |
| 7 | **Lab.** The lab keeps evaluating every genome with the config founder body (founder masks); campaign genome files carry the masks, and `GENOME_FORMAT` (`v3-lab/src/summary.rs:35`) becomes 13. |
| 8 | **Re-pins**, one cause, predeclared by the row: genome JSON and `Debug` digests, every draw stream that reaches a body event (the body-supply pin and its replay over seven genes), `tests/applied_trajectory.rs`, `tests/baseline_worlds.rs`, `tests/viability.rs` (default and GNU/Linux x86_64 pins, the latter re-measured at the same births by T29.F02's cross-built emulated Ubuntu 24.04 method), census pins (bench and server), `bench_artifacts` digests and rate literals, operator-key pins, the CLI's founder-size test, lab fixtures and the `GENOME_FORMAT` pin, the slow tier, frontend fixtures, reference specs, and the gate and goal epochs. No config schema or wire type changes, so `PROTOCOL_VERSION` stays. A re-chosen fixture seed keeps its precondition and assertions. |

## Architecture

Owners touched ([`docs/architecture.md`](../../architecture.md) §3): the
genome gets two body genes, the mask type and their edits; mutation samples
the gene and the bit and nothing else (rule 4); the creature's birth
transaction applies the masks, provisioning at conception and uptake at
finalization (it owns "inherited payload"); readers add the mask frequencies
to the body census and the bench formats them. Pays G6, whose row is
deleted from the file; no boundary changes. Shared rule "which
memory a child starts with": owner `creature::birth`, applied today only by
`Zygote::conceive` (`creature/birth.rs:155-158`, capture) and
`Zygote::finalize` (`birth.rs:217-224`, the constructor's argument); no
instrument builds a child's memory (the battery runs on zeroed memory,
`neighborhood/battery.rs:335`). Shared rule "a body gene's value": owner
`BodyGenome` (`genome/body.rs`), sampled by `mutation/body.rs` and applied at
`mutation/engine/mod.rs:222-225`. Shared rule "founder size anchor":
`FOUNDER_GENOME_SIZE_UNITS` (`creature/founder.rs:20`), now 87. Retained: the
frontend's hand-kept defaults (M2, accept paid by T30.F19); G2, G12, G15, G23 and G28
are untouched.

## Telemetry

| Signal | Kind | Source | Context carried |
| --- | --- | --- | --- |
| `petri.run.mutation_events_attempted` / `_applied`, `petri.operator=Body.MemoryProvisioning` and `Body.MemoryUptake`, and `petri.run.mutation_operator_funnel` | counter | applied mask events | `mutation.per_unit_rate` (`run.started` body) |
| bench `mutation_supply.operator_funnel_by_operator` `Body.Memory*` rows | summary field | the same counters | the bench config |
| bench sample `body` block, `memory_provisioning_bit_frequency`, `memory_uptake_bit_frequency` | summary block | the body census of living creatures | the bench config |

No config value or mechanism switch is added; the founder masks are a constant.

## Verification Plan

**Question.** Two all-on memory masks under the one per-unit law keep the
founder's supply at 0.485 events per birth, every memory slot passing as
today, and the three goal worlds persisting, while both masks are mutated
and reported; a viability failure, a goal-world extinction the epoch does
not show, a mask gene with no applied event in a goal world, or
missing bit frequencies in the goal readings shows it wrong.

| Check | Declared | Reason |
| --- | --- | --- |
| Benchmark profiles | `gate + goal` | A founder-size, default-rate and supply change read at 2,000 ticks against the goal epoch; the track names F02 its one goal-long carrier, so the masks' long-run frequencies are deferred to the next carrier. |
| Slow tests (`make rust-test-slow`) | `run` | The diff touches `crates/v3-lab` (`GENOME_FORMAT`, genome files). |

## Implementation Tasks

- [x] M1: `MemoryMask`, `MemoryMasks` and the two body genes with their edits; `BodyGenome::new` takes the masks; the one-gene replacements public and the two field-by-field rebuilds migrated to them first; every call site migrated (invariants 1, 2).
- [x] Founder masks, `FOUNDER_GENOME_SIZE_UNITS = 87`, `0.485 / 87` and the frontend reset value, fixture and tooltips (invariant 5); run `cargo test -p v3-core --test viability` first.
- [x] M2: update the copied values by hand (invariant 5) and write `WORKAROUND(T30.F19): the panel reads the server's resolved default config` at `MutationSection.tsx:11` and `EnergyLifecycleSection.tsx:50`.
- [x] Mask draws and operators (invariant 3).
- [x] Provisioning at conception, uptake at finalization (invariant 4).
- [x] Mask frequencies in the body census and bench `body` block (invariant 6); lab `GENOME_FORMAT` 13 (invariant 7).
- [x] Reference specs updated; re-pins with their cause (invariant 8); G6 deleted from `docs/architecture.md`.

## Verification

- [x] Viability first: `cargo test -p v3-core --test viability` on macOS aarch64 and the GNU/Linux x86_64 cross-built binary, pins and transcript in the readings. Both 30 passed; births unchanged (98, 94), the two mutation-off digests re-pinned on each platform ([readings](../../progress/readings/t29-f03.md#viability-run-first-2026-10-29)).
- [x] Focused tests (`genome::tests::body_tests`, `creature::birth::tests`, `mutation::engine::body_supply_tests`, `neighborhood::body_census`, `bench::body`): mask filter and flip; a bit outside `0..16` panics; founder 87 units and supply 0.485; the body-supply draw pin over seven genes; operator keys; genome serde with the masks; an all-on child inherits every slot; a cleared parent provisioning bit or a cleared child uptake bit leaves that slot at zero and every other slot passed; provisioning read from the parent's pre-mutation mask and uptake from the child's mutated mask; census frequencies against brute force.
- [x] Build: `cargo test --workspace --no-fail-fast` at `bd0948aa5`: 3,134 passed, 0 failed, 23 ignored; frontend `npm test` there: 680 passed; `node scripts/architecture-check.mjs`: clean. At `3e00c12c9` (test-fixture imports only, v3-core): `cargo check --workspace --all-targets`, `cargo fmt --all --check`, `make rust-clippy` clean; `cargo test -p v3-core --no-fail-fast`: 2,366 passed, 0 failed, 4 ignored.
- [x] `make check` and `make rust-test-slow`, on the tested commit `7c0ad3143`: `make check` exit 0; `make rust-test-slow` exit 0, 6 passed, 0 failed.
- [x] Gate and goal run once each (gate exit 0, `severe=false`; goal CLI exit 3, `severe=true`, see Performance and Goal Impact) (`make bench PROFILE=<p> FEATURE=t29-f03-heritable-memory-inheritance`); summaries at `docs/progress/features/t29-f03-heritable-memory-inheritance.json` and `-goal.json`; raw hashes, byte counts and times in the readings; series entries point to them; no full report staged.

## Performance and Goal Impact

**Predeclaration — written before the run.** Natural analog: maternal
effects whose strength is heritable; it reaches creatures through every
birth (which remembered values a newborn starts with) and through the two
units' carrying, replication and gestation cost every tick and birth.

Compute: a birth draws two more Bernoulli trials and rarely a mask event,
and filters two 16-slot arrays; the census adds an `O(16·N)` pass at sample
checkpoints. Gate `wall_clock_ms_per_creature_tick` is predeclared within the
25 % flag threshold against the gate epoch (`t29-f02-body-genes.json`), ±5 %
as a hypothesis; a `severe` blocks closure until remediation removes it or
the user accepts it.

Trajectories move with one cause (invariant 8): the gate's deterministic
block and the goal series differ from their epochs, and the gate and goal
epochs re-pin in the closing commit.

| Indicator | Expected | Shown wrong by |
| --- | --- | --- |
| Founder supply | exactly 0.485 events per birth (test): 80 × 0.485/87 ≈ 0.446 brain, 7 × 0.485/87 ≈ 0.039 body | any other value |
| 2,000-tick persistence, three worlds | every world persists as in the goal epoch (`t29-f02-body-genes-goal.json`, one seed per world); population shifts are observations, not a verdict: two more carrying units (+2.4 % of the founder's carrying) and 2.3 % fewer brain events per birth | an extinction the epoch does not show |
| Body events by gene | each of the seven genes about a seventh of body events; about 0.039 body events per founder-size birth, so several hundred events per mask per world at the epoch's 72,000 to 227,000 births | a mask gene with zero applied events in a world |
| Mask bit frequencies at 2,000 ticks | every bit of both masks near 1: about 3.5 × 10⁻⁴ flips per bit per birth, so at least 0.9 in every world as a hypothesis; no direction between bits or masks | a missing reading; a bit below 0.9 is reported as a selection or sweep candidate, not a failure |
| Memory-reading behavior (`decided_passes`, plasticity, neighborhood and drift readings) | may change through altered draws and through masked inheritance (a cleared bit zeroes a slot a brain may read); cleared bits are rare, so no direction is claimed | — |

**Measured verdict.** Gate: `severe=false` against both references (CLI exit 0; wall per
creature tick -2.28 % against the epoch). Goal: **`severe=true`** (CLI exit 3, make exit 2) from
`vm_steps` +53.6 % and `pass_cap_hits` +56.6 % per creature-tick, driven by Confluence
(vm_steps +229 %, decided_passes +388 %); accepted by the user with the justification below,
the gate and goal epochs re-pinned in the closing commit. All three worlds persist (no extinction tick);
Canyon ended at 356 against the epoch's 1,624 (minimum 5, one surviving clade). Both mask genes
have applied events in every world (Orchards 1,246 / 1,294, Canyon 229 / 226, Confluence 1,067 /
998 provisioning / uptake); both bit-frequency readings are present in every goal world, every
bit at or above 0.9 except Confluence (provisioning minimum 0.869, uptake minimum 0.676), reported
as selection or sweep candidates. Details:
[readings](../../progress/readings/t29-f03.md#benchmark-profiles-code-178a69625-2026-10-29).

Canyon's near-extinction is an observation, not a failure of the Verification Plan's extinction
criterion: no world went extinct, and the epoch's own Canyon minimum was 17; Canyon ended at 356
against 1,624 with one surviving founder clade against four.

Spec owner's justification: "T29.F03's goal severe (`vm_steps` +53.6 %, `pass_cap_hits` +56.6 % per creature-tick against `t29-f02-body-genes-goal.json`) is a trajectory consequence of the feature's seed-level behavior change, not a compute cost. The mechanism adds two Bernoulli trials and two 16-slot filters per birth (gate wall -2.28 %, goal wall +1.21 %). The rise comes from Confluence (`vm_steps` +229 %, `decided_passes` +388 %), the one world where an uptake bit fell to 0.676, while goal-wide `decided_passes` fell 46.3 %. With one seed per world, the masked-inheritance and altered-draw causes are not separable, and both follow from the two-mask design the user chose. All three worlds persist, and both mask genes mutate in every world. Accepting it re-pins the gate and goal epochs to the T29.F03 summaries in the closing commit."

User decision, 2026-10-29 (T29 track Notes "F03's goal severe", "Accept (Recommended)"): "Record the spec owner's justification and your acceptance. Re-pin the gate and goal epochs to the T29.F03 summaries in the closing commit (T29.F02 precedent)."

- Summaries: [gate](../../progress/features/t29-f03-heritable-memory-inheritance.json),
  [goal](../../progress/features/t29-f03-heritable-memory-inheritance-goal.json).
- Full readings: [`docs/progress/readings/t29-f03.md`](../../progress/readings/t29-f03.md).

## Success Criteria

- [x] Two heritable 16-bit masks, one genome unit each, decide slot by slot which of the parent's memory slots a child starts with: a slot passes when the parent's provisioning bit and the child's uptake bit are both set.
- [x] The founder sets every bit of both and is 87 units; its supply is 0.485 events per birth; the replication and gestation anchors are 87.
- [x] The goal readings report both masks' bit frequencies; the declared profiles and slow tests ran and their readings are recorded; G6 is deleted from `docs/architecture.md`.

## Notes for AI Agents

- Decision: memory inheritance is two 16-bit masks joined by AND, provisioning the parent's and uptake the child's, founder all-on (user, 2026-10-22, track Notes "F03").
- Decision: audit row M1 is an in-feature refactor of this feature ([readings](../../progress/readings/t29-f03.md)).
- Decision: the config panel's hand-copied defaults stay deferred (user, 2026-10-29, track Notes, "Keep deferral": "Update the copies by hand in F03 with a WORKAROUND(T29.F03) marker. Record your choice as a Decision. The real fix stays unpaid and gets proposed as a row at closure. Smallest scope.").
- Exception: the plan was committed without a `ready` challenge verdict; round 3's only upheld blocker, the record of the M2 decision, is settled by the user (track Notes "F03's plan commit", user, 2026-10-29, "Accept as resolved": "Treat the procedural blocker as settled by the track-Notes record. Commit the spec now without another round.").
- Exception: user, 2026-10-29, T29 track Notes "F03's goal severe", "Accept (Recommended)": the goal severe (`vm_steps`, `pass_cap_hits`, driven by Confluence) is accepted as a trajectory consequence of masked inheritance and altered draws; gate and goal epochs re-pinned to `t29-f03-heritable-memory-inheritance.json` and `t29-f03-heritable-memory-inheritance-goal.json` in the closing commit.
- Deferred: accept, the config panel's hand-kept defaults and founder size (`frontend/src/components/config-panel/runtime/MutationSection.tsx:11`, `EnergyLifecycleSection.tsx:50`, audit M2), paid by T30.F19 (user, 2026-10-29, T30 track Notes "F19").
- Deferred: review step-back (design lens), expose core-resolved defaults and founder counts through server metadata and consume them in the panel; covered by the user's "Keep deferral" decision (track Notes), reported to the user at closure and paid by T30.F19.
- Deferred: the masks' long-run bit frequencies are read by the next goal-long carrier, T27.F02 (its bench `body` block carries them).
- Cost: `/usage` totals not collected in-session (a user command); implementer passes 3 (build, self-review, remediation) with advisor consults 2, 1, 2; spec-owner resumes after the Plan step 5; Codex spec challenge rounds 3, final verdict not-ready, closed by the user's plan-commit exception; final review findings: correctness 1 P1 (decision record, fixed) and 1 P2 (fixed), design 0 P1 and 1 step-back (deferred to T30.F19), code health 0 P1 and 1 P2 (fixed); T30.F19 track-design review 2 runs, first 2 P1 and 1 P2 (fixed), second clean.
