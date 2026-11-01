# T31.F01 — Which Reward Each Learner Listens To

**Status**: Complete
**Last updated**: 2026-11-01
**Feature**: T31.F01
**Track**: [T31 — Reward Learning](../../roadmaps/t31-reward-learning.md)

## Goal

The learning census counts every reward-modulated learner on a reachable
node, edge learners per outcome channel and surface and scale learners per
outcome channel, and reports those counts on the live telemetry stack and in
every benchmark persistence sample. An observer can read, per channel and per
surface, how many reward-modulated learners the population carries and
whether each channel's share of the plastic learners grows or shrinks over a
run.

## Non-Goals

- No change to learning, the update law, the outcome bank, reward-source
  mutation or any draw: F01 is measurement only (track Notes).
- No input, memory or compute-node reward category; T31.F04 and T31.F05
  extend this census with theirs.
- No drift, at-clamp or retention breakdown per channel.
- No change to an existing family, attribute or census row:
  `petri.tick.plastic_edges` and its `petri.plasticity_learning` split stay
  as they are, so the note's §2 share series continues.
- No server, inspector or frontend change: the inspector already shows each
  learner's reward source.

## Inputs and Invariants

Inputs: the T31 row and Notes, the track's first success criterion, the
[reward sources note](../../strategy/reward-sources-research-2026-10-29.md)
§2 (the share falls from about 0.5 to about 0.2 in two healthy long runs;
`petri_tick_plastic_edges_by_source` is lone versus bundle, not the channel)
and the [T31 design review](../../progress/readings/t31-design-review.md)
rows Q2 (scale learners count too) and R2-F1 (each later source row extends
this census). Facts and options: [readings](../../progress/readings/t31-f01.md).

| # | Invariant |
| --- | --- |
| 1 | **What counts.** Exactly the learners the census already counts: every edge learner (lone edge, member override, member inheriting `member_default`) and every scale learner on a node in the creature's cached reachable set. A learner is reward-modulated when its effective `Learning` (the learned-state view's `LearnedEdge.learning`, `LearnedScale.learning`) has `modulation: Some`; its channel is `modulation.reward_source`. The census never re-resolves a member's learning from the bundle. |
| 2 | **Edges.** `PlasticityCensus.edges_by_reward_source: [[u64; 2]; OUTCOME_CHANNEL_COUNT]`, indexed `[channel][surface]` in `OutcomeChannel::ALL` then `SURFACE_KEYS` order, every cell always present, zero included. |
| 3 | **Scales.** `PlasticityCensus.scales_by_reward_source: [u64; OUTCOME_CHANNEL_COUNT]`, in `OutcomeChannel::ALL` order. Bundle members are sink edges (`genome/cgp/bundle.rs:1-8`), so every scale learner sits on the sink surface and the scale breakdown carries the channel alone. |
| 4 | **Partition.** For each surface `s`, `Σ_c edges_by_reward_source[c][s] = edges[1][s].edges` (the reward-modulated pathway's count); `Σ_c scales_by_reward_source[c]` is the number of scale learners whose learning is modulated, at most `Σ scales[i].scales`. Pure Hebbian learners are in neither. A v3-core proptest asserts both over drawn learner sets, whatever cases are drawn. |
| 5 | **Keys.** `OutcomeChannel::as_key()` in `contracts/brain_io.rs` is the one key: `energy_delta`, `action_success`, `damage_delta`, `offspring_success`. The census's `REWARD_SOURCE_KEYS` is built from it in `OutcomeChannel::ALL` order. The attribute is `petri.plasticity_reward_source`, beside the other `petri.plasticity_*` keys, so a later source row adds values to the same attribute. |
| 6 | **Rule keys move to their owner (audit R1).** `runtime::plasticity::{PlasticityKind, RULES}` and the census's `rule_key` are deleted. The census reads `Learning`'s `rule`, `modulation` and `lamarckian` directly, counts rules in `HebbianRule::ALL` order and keys them with a new `HebbianRule::as_key()` in `genome/learning.rs`. Key strings and order are unchanged, so `petri.tick.plastic_edges_by_rule` and the bench `edges_by_rule` rows render identically. |
| 7 | **Bench sample.** `PlasticityCensusBlock` (`v3-cli/src/bench/tracking.rs`) adds `edges_by_reward_source` rows `{reward_source, surface, edges}` (8 rows) and `scales_by_reward_source` rows `{reward_source, scales}` (4 rows), every row present, both `#[serde(default)]` and empty in a block stored before F01. The summary keeps the block whole, so no keep-list or summary version changes. |
| 8 | **Pins.** Eight literals in `bench/census_pins.rs` hold a `plasticity_census` block and are re-pinned for the added rows, a predeclared re-pin the header comment records: `REPORT_PINS` `persistence[i].last.plasticity_census` and `persistence[i].samples` for `i` in 0..3, `CRAFTED_PINS` `sample` and `EXTINCT_PINS` `sample`. Every other pin literal is unchanged, and each re-pinned value's JSON with the two new keys removed wherever they nest equals its value before F01. |
| 9 | **No behavior change.** The census reads genomes, cached reachability and learned state, executes no brain and draws no RNG; no trajectory, config field or existing output moves. |

## Architecture

F01 touches readers (`neighborhood/plasticity_census.rs`, the census owner
under section 3's "every population calculation, computed once with one
definition"), `contracts` (the outcome channel vocabulary gains its key),
the genome (`HebbianRule` gains its key) and `runtime`, which loses the
census-only `PlasticityKind` and `RULES` (`runtime/plasticity/kind.rs`), a
reader concern held below the readers. The shared rule it reads, which
reward a learner listens to, is owned by the genome's `Learning`
(`genome/learning.rs:28-60`) and resolved per learner by runtime's
learned-state view (`runtime/plasticity/learned.rs:518-554` `LearnedEdge`,
`LearnedScale`; `:655-675` `edges`, `scales`); the census reuses that view
and adds no resolution of its own. `v3-telemetry` (`metrics.rs`
`plasticity_values`) and `v3-cli` (`PlasticityCensusBlock::observe`) only
format the census's results. F01 pays no known debt, extends neither G28
nor G29, and changes no boundary, so `docs/architecture.md` is unchanged.

## Telemetry

| Signal | Kind | Source | Context carried |
| --- | --- | --- | --- |
| `petri.tick.plastic_edges_by_reward_source` | gauge, sampled at the snapshot tick (new family; `metrics/tests.rs` expected-families row; `petri_tick_plastic_edges_by_reward_source` in `scripts/telemetry-dashboards-check` `always_names`) | reachable reward-modulated edge learners per channel and surface (invariant 2), all 8 series always exported | `petri.plasticity_reward_source` ∈ `{energy_delta, action_success, damage_delta, offspring_success}`, `petri.surface` ∈ `{compute, sink}` |
| `petri.tick.learned_scales_by_reward_source` | gauge, sampled at the snapshot tick (new family; expected-families row; `always_names`) | reachable reward-modulated scale learners per channel (invariant 3), all 4 series always exported | `petri.plasticity_reward_source` |
| `petri-run.json` panel "Reward-modulated learners by outcome channel (sampled)" | dashboard panel | the two families above | edge counts by channel and surface, scale counts by channel |
| `petri-run.json` panel "Reward-modulated share by outcome channel (sampled)" | dashboard panel | the two families over `petri_tick_plastic_edges` (summed over pathway, per surface) and `petri_tick_learned_scales` (summed over inheritance) | each channel's share of all plastic edges on a surface, so a surface's four shares sum to the note's §2 reward-modulated share, and each channel's share of all learned scales |

No config value or mechanism switch is added, so there is no recorded
configuration. The panels follow the plasticity group's description style
(what each key means, "Sampled at each snapshot").

## Verification Plan

**Question.** F01 claims the census counts every reachable reward-modulated
learner under exactly its outcome channel, an edge also under its surface,
with nothing else changing; a channel total that differs from the pathway's
count, a gate work counter off 0%, or a gate deterministic block that
differs from the epoch's other than by the two new census lists would show
it wrong.

| Check | Declared | Reason |
| --- | --- | --- |
| Benchmark profiles | `gate` | The new rows enter every stored persistence sample, so the telemetry features' `none` ground (no stored summary content) does not hold; the gate's deterministic blocks show in seconds on real worlds that only the census gained rows and no trajectory moved, and no population reading is in question. |
| Slow tests (`make rust-test-slow`) | `not run` | No `crates/v3-lab` change. |
| Telemetry overhead check | `run`, default `run` workload | The workflow's telemetry rule 3 runs it when a feature adds work to a run; the census does a little more per learner in every metrics snapshot of `v3-cli run`, which `scripts/telemetry-overhead` measures on that path. |
| Parent comparison | `not run` | It stands in for the gates a telemetry feature skips; F01 runs the gate, whose deterministic blocks answer the same behavior question. |

## Implementation Tasks

- [x] R1 (invariant 6): delete `PlasticityKind`, `RULES` and `rule_key`; add `HebbianRule::as_key()`; the census reads `Learning` directly.
- [x] Add `OutcomeChannel::as_key()` and the census's `REWARD_SOURCE_KEYS`, `edges_by_reward_source`, `scales_by_reward_source` and their keyed iterators (invariants 1–5), with unit tests and the partition proptest in `neighborhood/plasticity_census_tests.rs`, and the new keys in `every_attribute_key_is_distinct`.
- [x] Export the two families, their expected-families rows and `always_names` entries, and add the two `petri-run.json` panels beside the plasticity group's.
- [x] Add the two `PlasticityCensusBlock` lists (invariant 7), re-pin the eight pins that hold the block (invariant 8), and add the rows to the `plasticity_census` paragraph of `docs/reference/v3-cli-contract-spec.md`.

## Verification

- [x] Census unit tests and proptest: `cargo test -p v3-core --lib neighborhood::plasticity_census` -> 15 passed; `cargo test -p v3-core` -> pass.
- [x] Telemetry families: `cargo test -p v3-telemetry` -> pass.
- [x] Census pins: `cargo test -p v3-cli census_pins` -> 5 passed; the eight re-pinned values minus the new keys equal their pre-F01 JSON, recorded in the [readings](../../progress/readings/t31-f01.md).
- [x] Build and style: `cargo check --workspace --all-targets`, `cargo fmt --all --check` -> clean.
- [x] Dashboards: `scripts/telemetry-dashboards-check` -> exit 0 with both new panels returning data; closed under the Exception in Notes. Exit 1 on the user-authorized rerun (2026-11-01) as on the two runs before it: panels 80 and 81 return data; the only failing query is `petri-performance / Brain compute per creature-tick / A`, which F01 does not touch, empty because the first snapshot lands after the workload's extinction ([readings](../../progress/readings/t31-f01.md)).
- [x] Gate: summary stored at `docs/progress/features/t31-f01.json`, series entry pointing to it, no full report staged.
- [x] Overhead: `scripts/telemetry-overhead` result in Performance. Pass on the user-authorized fresh check (2026-11-01).
- [x] `make check` -> exit 0 (tested commit 007033b1d, rebased onto main after T30.F11 and T30.F19 closed; the pre-rebase pass was 1eadfb23e).

## Performance and Goal Impact

**Predeclaration — written before the run.** F01 is an observation feature
with no natural analog to name: it adds counts to a reader. Gate
(`make bench PROFILE=gate FEATURE=t31-f01`) against the gate epoch in the
series index: every deterministic block identical to the epoch's except
each `plasticity_census` block gaining `edges_by_reward_source` and
`scales_by_reward_source`, and every work counter at 0.000000%, since no
simulation code path changes. A counter off 0% or any other differing block
is a defect, not a cost. Expected cost: a few integer additions per learner
in each census pass, outside the tick loop; wall-clock time per creature
tick is compared and labelled as the gate does and expected inside its flag
threshold. No indicator can move, so none has a direction.

Overhead check, predeclared: `scripts/telemetry-overhead` with the default
`run` workload (`v3-cli run --seed 7` on `telemetry/overhead-world.json`,
`T` from `docs/progress/readings/t21-f01.md`), the production stack up for
both sides, the pair count set by the script's five-run spread rule (16, 24
or 32), and its statistic: pass when the 90% interval's upper bound of the
median ratio is below 1.10, fail when the lower bound is at or above it,
otherwise inconclusive, as is reaching the 300 s cap. Expected: pass. An
inconclusive result is reported to the user, never rounded to a pass or
extended.

**Measured verdict.** Gate: `make bench PROFILE=gate FEATURE=t31-f01`,
CLI exit 0 (`v3-cli status`), outer `make` exit 0 (observed), `severe=false`
against the epoch `t29-f03-heritable-memory-inheritance.json`; report
`.bench-artifacts/t31-f01/gate.json` (167,780 bytes, ignored), summary
[gate](../../progress/features/t31-f01.json) (39,720 bytes). Holds: every
work counter at 0.000000 %; the deterministic block differs from the epoch's
only by `edges_by_reward_source` and `scales_by_reward_source` added to the
three `plasticity_census` blocks; wall clock per creature tick 0.0025406 ms
vs 0.0026365 ms (-3.64 %), inside the 25 % flag. Overhead check, user-authorized fresh check (2026-11-01, new 300 s cap): `scripts/bench-wait scripts/telemetry-overhead` (default `run` workload, T=6908, production stack up for both sides), exit 0, verdict **pass**: spread 0.1045 (n = 32), 32/32 pairs, median ratio 1.0205, 90% interval [1.0063, 1.0309], below the 1.10 ceiling; `self_time_us` 0.548 per tick; 264.9 s of 300 s used. It supersedes the two earlier inconclusive attempts on a more loaded host ([readings](../../progress/readings/t31-f01.md)).

- Summary of the declared profile: [gate](../../progress/features/t31-f01.json).
- Full readings: [`docs/progress/readings/t31-f01.md`](../../progress/readings/t31-f01.md).

## Success Criteria

- [x] The census, the two telemetry families and every benchmark persistence sample report reward-modulated edge learners per outcome channel and surface and scale learners per outcome channel, and the partition (invariant 4) holds.
- [x] The two dashboard panels show, over a run, each channel's count and its share of the plastic learners.
- [x] No trajectory or existing output changes: the gate's deterministic blocks match the epoch's but for the new census lists, and every work counter is at 0%.

## Notes for AI Agents

- Decision: audit row R1 ([readings](../../progress/readings/t31-f01.md)) is in-feature.
- Deferred: code-health review P3, `crates/v3-cli/src/bench/tracking/tests.rs` `REWARD_SOURCES` hand-mirrors `REWARD_SOURCE_KEYS` in a test fixture; advisory, not remediated. Correctness and design lenses raised no findings.
- Exception: `scripts/telemetry-dashboards-check` exits 1 on all three runs, only on `petri-performance / Brain compute per creature-tick / A`, outside F01's diff; its `> 0`-guarded creature-tick rate is empty because the check's workload (overhead-world, seed 7) is extinct by tick ~800 and the first snapshot landed at tick 1,781. Panels 80 and 81 return data. User decision 2026-11-01: "Accept as exception, propose fix row"; the fix row is proposed at closure.
- Cost: `/usage` totals not collected; implementer passes 4 (build, self-review, two telemetry verification passes; advisor consults 2, 1, 2, 2); spec-owner resumes after Plan 0; Codex challenge rounds 2, final verdict `ready`; final review findings: correctness 0, design 0, code health 1 P3.
