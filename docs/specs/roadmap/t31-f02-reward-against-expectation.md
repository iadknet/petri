# T31.F02 — Reward Against Expectation

**Status**: Complete
**Last updated**: 2026-11-14
**Feature**: T31.F02
**Track**: [T31 — Reward Learning](../../roadmaps/t31-reward-learning.md)

## Goal

Every reward-modulated learner, an edge's or a bundle scale's, changes its
value by its outcome channel minus the running expectation it has formed of
that channel, not by the raw channel. The expectation moves toward each
tick's signal at the learner's own heritable tracking rate, and the energy
and damage channels reach the law on the creature's energy scale. A synapse
that always loses the same metabolic energy stops unlearning from it, and a
better or worse tick than usual still teaches it.

## Non-Goals

- No centering of the Hebbian term: T31.F06, a user decision after this
  feature's reading (track Notes).
- No input, memory or compute-node reward source and no expectation switch
  (T31.F04, T31.F05); no intake sensor (T31.F03); no new outcome channel.
- No change to the outcome bank itself, to `PreviousOutcome` (the brain
  still senses the raw bank through its existing read), to trace decay,
  retention, the Phase 2.5 zero floor or any other learning parameter.
- No census of tracking rates or expectations; F01's per-channel census is
  this feature's population reading.

## Inputs and Invariants

Inputs: the T31 row and Notes (2026-10-29 decisions: the tracking rate is
heritable per learner; the expectation is runtime learned state beside the
trace; the energy scale is `creature::body::energy_scale`), success
criterion 2, the [reward sources note](../../strategy/reward-sources-research-2026-10-29.md)
§1 and §3.1 (`M = R − b`, Frémaux & Gerstner 2016), the
[T31 design review](../../progress/readings/t31-design-review.md) row F2, and
T31.F01's per-channel census (`edges_by_reward_source`,
`scales_by_reward_source`). Options, research and code facts:
[readings](../../progress/readings/t31-f02.md).

Vocabulary: a learner's **read signal** `s` is its channel of the tick's
outcome bank after the outcome read (invariant 2); its **expectation** `e`;
its **tracking rate** `α`.

| # | Invariant |
| --- | --- |
| 1 | **Field.** `RewardModulationConfig` gains `expectation_rate: f32`, JSON key `expectation_rate`, always written. `Learning::in_range` requires it finite in `[0, 1]`, so `validate_graph` rejects a loaded value outside it. It carries no genome unit and no complexity. `Learning` is stored inline on every `GraphEdge`, as `trace_decay` is, so the edge grows from 40 to 44 bytes (`genome/cgp/edge.rs` size check); no layout change is in scope. |
| 2 | **Signal scale.** `run_reward_learning` (`simulation/tick.rs`) hands the update law the tick's bank through the one outcome read (R3: `sensors::static_inputs::outcome_read`, today's `previous_outcome_read`) at `energy_scale(creature.genome.body(), &sim.config.energy.capacity)`: `EnergyDelta / scale` clamped to `[−1, 1]`, `DamageDelta / scale` clamped to `[−1, 0]`, `ActionSuccess` and `OffspringSuccess` as computed. `creature.previous_outcome` still stores the raw bank, which the sensor reads through the same function next tick. No constant is added. |
| 3 | **Expectation state.** Every edge learner and scale learner carries a runtime `expectation: f32`, `0.0` at every birth, founder or child, Lamarckian or not. It is never seeded, captured, inherited or stored in the genome or the learning layout, and `begin_tick`'s decay and relaxation do not touch it. |
| 4 | **Law.** In Phase 2.5, for every initialized reward-modulated learner (the set the reward step updates today), in this order: `δ = s − e`; `x ← clamp(x + η·δ·trace, ±weight_clamp)` (`three_factor` with `δ` for the signal); `e ← e + α·(s − e)`. The expectation moves on every such step, whatever the trace. `plasticity_updates`, `plasticity_changes` and their reward-modulated twins count the value step exactly as today; the expectation's move is not counted. No RNG, no energy. |
| 5 | **Expectation step.** The pure step in `runtime/plasticity/rules.rs` computes `(1 − α)·e + α·s` in f64 from the f32 inputs, rounds it to f32 and clamps it to the closed interval between `e` and `s`, so on stored f32s the moved expectation lies between `e` and `s` inclusive, `α = 0` returns `e` exactly, `α = 1` returns `s` exactly, and no intermediate overflows. `s` is bounded by the read (invariant 2) and `e` stays within the range of the signals it has tracked and 0. A v3-core proptest asserts these over drawn finite `(s, e, α ∈ [0, 1])`. |
| 6 | **Birth draw.** `draw_modulation` draws, in order, the channel, the trace decay and then the rate: `u = gen_range(−4.0f32..=0.0)`, `α = 10ᵘ`, log-uniform over `[10⁻⁴, 1]` (R2's `draw_rate`). `EnableRewardModulation` and every bundle-creation learning draw (`draw_mode`, `mutation/graph/bundle.rs`) reach it through `draw_modulation`. |
| 7 | **Operator.** `GraphOperator::MutateExpectationRate`, appended at `ALL[33]`, key `Graph.MutateExpectationRate`, weight 4, `Neutral`, `Δgenome_size` 0, eligible on `is_reward_modulated` targets, broadcast like `MutateTraceDecay`: one `u = gen_range(−1.0f32..=1.0)`, each target `α ← (α·(1 + 0.3u)).clamp(10⁻⁴, 1)` (R2's `step_rate`; a loaded rate below the floor steps up to it). The Graph catalog becomes 34 operators at total weight 77. |
| 8 | **View and wire.** `LearnedEdge` gains `expectation: Option<f32>`, `Some` exactly when `trace` is. The server's `LearnerModulation` gains `expectation_rate`, its `EdgeLearner` and `LearningEdge` gain an optional `expectation` beside `trace`, and `From<CoreLearning>` destructures the core structs exhaustively (R4); `PROTOCOL_VERSION` becomes `v3alpha25`. The generated TypeScript types follow, `brainLearning.ts` projects `expectation` as it projects `trace`, and the inspector's plasticity badge and detail, which render edge learners, state the tracking rate beside the trace decay. Scale slots, which show neither trace decay nor trace today, are unchanged. |
| 9 | **Identity.** `GENOME_FORMAT` becomes 16 (`v3-lab/src/summary.rs`, a modulated learning's JSON gains a key). Founders carry no learning, so founder-only runs with mutation off (`tests/viability.rs`) are unchanged. Every mutation-on pin may move (`tests/baseline_worlds.rs`, `tests/applied_trajectory.rs`, the mutation and recruitment tests, `v3-cli/src/bench/census_pins.rs`, `v3-cli/tests/bench_artifacts.rs`, the T30.F13 living-census pins in `v3-telemetry` and `v3-server`, and `mutation/engine/draw_stream_tests.rs`, the persistence-cadence fixture seed in `v3-cli/src/bench/run/tests.rs`, re-chosen as the lowest surviving seed as at earlier closures), from three causes this feature predeclares: the extra birth draw, the operator catalog and the law. |

## Architecture

F02 touches `runtime` (the learning update law and learned values, its
owner in section 3), the genome (`Learning` gains a stored attribute),
`mutation` (a draw and an operator; it samples, the genome's writers apply),
`simulation` (the Phase 2.5 scheduler call), `sensors` (the outcome read is
renamed), and `v3-server` and `frontend` (transport and display only). The
shared rule it changes is what a learner's reward is: owned by runtime's
reward step (`runtime/plasticity/learned.rs:344-384`), applied only from
`run_reward_learning` (`simulation/tick.rs:759-785`). The energy-scale rule
it reuses is owned by the outcome read (`sensors/static_inputs.rs:75-89`),
which the `PreviousOutcome` sensor already applies (`:170`), and by
`creature::body::energy_scale` (`creature/body.rs:46-55`); simulation may
import both (section 3 order), so no rule is copied. The expectation is
runtime state beside the trace (rule 5), never genome or layout data. F02
pays no known debt, changes no boundary and does not change the desired
architecture, so `docs/architecture.md` is unchanged.

## Telemetry

| Signal | Kind | Source | Context carried |
| --- | --- | --- | --- |
| `petri.run.reward_modulated_updates`, `petri.run.reward_modulated_changes` (existing) | counter | the reward step's value updates under invariant 4, same definition | none added |
| the mutation families keyed by operator (existing, `v3-telemetry/src/metrics.rs:740-778`) | counter | gain the `Graph.MutateExpectationRate` key from `GraphOperator::ALL` | the families' existing operator attribute |
| `petri.tick.plastic_edges_by_reward_source`, `petri.tick.learned_scales_by_reward_source` (F01) | gauge, sampled at the snapshot tick | unchanged; the reading of which channels evolution keeps under the new law | unchanged |
| the `reward_learning` phase span of the tick trace (existing, `v3-telemetry/src/trace.rs`) | trace span | gains `petri.config.energy.capacity.reference` and `petri.config.energy.capacity.sensor_scale`, the existing values the sensor-assembly span already carries | the scale the outcome bank is read at |

No config value or mechanism switch is added: the rate is a genome
attribute, carried in the `creature.genome` record bodies with no edit.

## Verification Plan

**Question.** F02 claims every reward-modulated learner learns from its
energy-scaled signal minus its own running expectation at a heritable rate,
and that the goal worlds keep their populations under it; a focused test
where a constant signal keeps teaching after the expectation reaches it, a
goal world that loses persistence against the epoch, or a gate cost per
creature-tick past its flag would show it wrong.

| Check | Declared | Reason |
| --- | --- | --- |
| Benchmark profiles | `gate + goal` | A change to the update law, a birth draw and the operator catalog is a production behavior change whose question (viability, early per-channel census) a 2,000-tick reading answers; T31 names no goal-long carrier (see Notes). |
| Slow tests (`make rust-test-slow`) | `run` | `crates/v3-lab` changes (`GENOME_FORMAT` 16). |

## Implementation Tasks

- [x] R1: compose one `Quantity` (`config`, `birth`, `value`, `trace`, `expectation`, `seeded`) into `EdgeLearner` and `ScaleLearner`; `decay`, `relax` and `reward` each become one `Quantity` step run over every quantity of a backend, behavior unchanged before the law changes.
- [x] R2: `draw_rate`, `step_rate` and `RATE_MIN` in `mutation/graph/hebbian.rs`; retention's law calls them on its deficit, its draws unchanged.
- [x] R3: rename `previous_outcome_read` to `outcome_read` and its doc to the shared rule.
- [x] Invariants 1–5: the field, the scaled bank in `run_reward_learning`, the expectation and the law (a pure expectation step in `runtime/plasticity/rules.rs`), the step proptest, and focused tests that a constant signal stops moving a weight as the expectation reaches it while a change from it still does, and that a child's expectation is 0, plus a scheduler-level test that `run_reward_learning` hands learning the energy-scaled bank under both `SensorScale` values while `previous_outcome` stays raw. Run `cargo test -p v3-core --test viability` first.
- [x] Invariants 6–7: the birth draw and `MutateExpectationRate` with its catalog entries and tests.
- [x] Invariant 8 with R4: the view, the wire, `v3alpha25` (above T27.F04's `v3alpha24`), the generated types, the inspector sentence and the server and frontend fixtures that hold a modulation.
- [x] Invariant 9: `GENOME_FORMAT` 16 with its history line; re-pin the mutation-on pins on the tree rebased onto T27.F04 (`7a420c500`), each re-pin's cause named in its commit.
- [x] Reference docs: `docs/reference/v3-graph-backend-spec.md` §13 (the struct, the expectation and the Phase 2.5 law), `v3-mutation-spec.md` (the operator row, the enable law, 34 operators at 77), `v3-server-api-protocol-spec.md` (`v3alpha25`).

## Verification

Every item below runs on the tree rebased onto T27.F04 (`7a420c500`); the
results recorded before the rebase are superseded.

- [x] Focused tests: `cargo test -p v3-core --no-fail-fast` (lib and every test target) -> pass; the draw-stream hashes and the four sampled trajectory digests re-pinned, every other v3-core pin holds.
- [x] Viability: `cargo test -p v3-core --test viability` -> 30 passed, run first.
- [x] Server, lab, telemetry and CLI: `cargo test -p v3-core -p v3-lab -p v3-telemetry -p v3-cli -p v3-server --no-fail-fast` -> pass; `gate_profile_has_no_severe_regression_against_series_references` passes once the gate epoch is re-pinned to `t31-f02` after the user accepted the severes.
- [x] Frontend: `make frontend-lint frontend-test frontend-build` -> pass (716 tests).
- [x] Lint and format: `cargo check --workspace --all-targets`, `cargo fmt --all --check`, `make rust-clippy`, `make clone-check` -> clean.
- [x] Slow tier: `make rust-test-slow` -> exit 0 (6 passed) on `ba7a0d3ff`.
- [x] Gate and goal: summaries at `docs/progress/features/t31-f02.json` and `t31-f02-goal.json`, local raw hash, byte count and verification time checked, series entries pointing to them, no full report staged.
- [x] `make check` -> exit 0 on the tested commit `ba7a0d3ff`.

## Performance and Goal Impact

**Predeclaration — written before the run.** Natural analog: phasic
dopamine reports reward against a learned prediction, the tonic level being
the baseline (reward prediction error); the expectation is per synapse
because Petri's learners already listen to their own channels. It reaches
creatures only through their own outcomes: what they eat, spend, suffer and
spawn.

Gate (`make bench PROFILE=gate FEATURE=t31-f02`) against the gate epoch
(`docs/progress/features/t27-f04.json`): trajectories move (the birth draw,
the catalog and the law), so deterministic blocks and work counters differ
and are not defects; the cost added is one outcome read per creature with a
modulated learner and three multiply-adds per modulated learner per tick,
expected inside the gate's wall-time flag per creature tick. A severe flag
blocks closure until the user accepts it or remediation removes it.

Goal (`make bench PROFILE=goal FEATURE=t31-f02`) against the goal-worlds
epoch (`docs/progress/features/t27-f04-goal.json`): each of Orchards, Canyon
and Confluence keeps a living population at 2,000 ticks as in the epoch. No
direction is predeclared for the reward-modulated share or any channel's
share in F01's census (the neutral share is unverified, note §2), nor for
any other indicator. A lost world is a finding for the spec owner, not a
re-pin. No diversity or cognition measure is added.

**Measured verdict.** Measured on the tree rebased onto T27.F04 (`7a420c500`,
HEAD `58fa6b207`), release build, Apple M1 Pro, one run per profile, sequential.
Both profiles ended `severe: true` against their `t27-f04` epochs and no world
went extinct. The run on `4eb673dce`, before the rebase, is superseded.

| Profile | CLI exit | `make` exit | `severe` | Summary | Raw (local, ignored) |
| --- | --- | --- | --- | --- | --- |
| gate | 3 (`measurement_evidence.cli_exit`) | 2 (shell) | true | `t31-f02.json`, 49,403 B, sha256 `0da690cb94052d90cdd863c4574c2f67f40eb1ed847a9a7e50a161e0e250cdd1` | `.bench-artifacts/t31-f02/gate.json`, 197,844 B, sha256 `c40ac9f84b9ab13481df97f03400305c2d68954b868d2ccf22995766a62cfe1e` |
| goal | 3 (same) | 2 (shell) | true | `t31-f02-goal.json`, 889,678 B, sha256 `b549766513a62744bdaaafe0a8ad16b551097d902c20f225c73879ed4d270bd7` | `.bench-artifacts/t31-f02/goal.json`, 7,948,876 B, sha256 `6286136c003510aa1212f1050e390fd7c898b74e9436dd551e93745a63aedd92` |

Thresholds: work flag 10%, work severe 50%, wall flag 25%, wall severe 100%,
wall levels not fatal. Severe flags, each against the epoch:

- Gate `plasticity_updates`: 0.914138 against 0.470596 per creature tick,
  +94.25%, severe. Not predeclared as an expected movement; trajectories move
  on this tree (the predeclaration says so for work counters).
- Gate `decided_passes`: 0.000427 against 0.000000, severe (no percentage, the
  reference is zero); 61 decided passes in 143,009 creature ticks, 59 in seed 22.
- Goal `vm_steps`: 1.086231 against 0.529221 per creature tick, +105.25%,
  severe. Seed 33 (Confluence) holds 19.0 M of the 28.8 M steps (1.888 per
  creature tick). Not predeclared. Every other goal counter is `ok`,
  `plasticity_updates` -33.50% and `decided_passes` -70.98% among them.

Wall time per creature tick: gate 0.004079 ms against the epoch's stored
0.002932 ms, +39.13%, would flag at 25%; goal 0.009295 ms against 0.008514 ms,
+9.17%, inside the flag. The epoch carries no wall comparison
(`wall_clock: null`), so the CLI records no wall level in either summary.

Goal persistence at 2,000 ticks: no world went extinct. Final / minimum /
plateau population, Orchards 6,719 / 3,400 / 6,849 against 6,143 / 3,432 /
6,694; Canyon 1,343 / 8 / 1,192 against 2,169 / 22 / 1,722; Confluence
6,369 / 394 / 5,653 against 4,874 / 261 / 4,445. Canyon runs below the epoch
on all three. The goal summary records `dirty: true` (the gate summary was
staged, not committed, when the goal run began). The user accepted the three
severes (gate `plasticity_updates` and `decided_passes`, goal `vm_steps`) on
2026-11-14, after being shown these readings: "Accept, merge". The gate and
goal-worlds epochs are re-pinned to these summaries; no threshold or test
changed, and the goal-long epoch is unchanged.

- Summaries: [gate](../../progress/features/t31-f02.json),
  [goal](../../progress/features/t31-f02-goal.json).
- Full readings: [`docs/progress/readings/t31-f02.md`](../../progress/readings/t31-f02.md).

## Success Criteria

- [x] Every reward-modulated learner learns from its energy-scaled signal minus its running expectation at its own heritable tracking rate, with no global time constant or fixed scale constant (track criterion 2).
- [x] The rate is drawn at modulation's birth and stepped by `MutateExpectationRate`; the expectation starts at 0 at every birth and is never inherited.
- [x] The inspector states each modulated edge learner's tracking rate and the brain view carries its expectation beside its trace; gate and goal summaries are stored.

## Notes for AI Agents

- Decision: R1 (audit, in-feature): edge and scale learners compose one `Quantity`, whose `decay`, `relax` and `reward` steps run over every quantity of a backend; a later learner state goes on `Quantity`, not on both learner kinds.
- Decision: R2 (audit, in-feature): the log-uniform rate law is `draw_rate` and `step_rate` with `RATE_MIN`; retention and the expectation rate both call it.
- Decision: R3 (audit, in-feature): `outcome_read` is the one rule putting an outcome bank on the creature's energy scale, shared by the `PreviousOutcome` sensor and the reward step.
- Decision: R4 (audit, in-feature): the server's `From<CoreLearning>` destructures the core learning structs exhaustively, so a new field fails to compile until the wire carries it.
- Deferred: the long-run reward-modulated share (note §2: the decline appears after about 60,000 ticks) is not read by this feature; T31 names no goal-long carrier and 40,000 ticks would not reach it, so the user's F06 decision reads F01's per-channel census on long runs after closure.
- Cost: `/usage` totals not recorded (user command, not supplied); 4 implementer passes (build, self-review, post-review remediation, rebase re-pin) with 2, 1, 2 and 2 advisor consults; 4 spec-owner resumes after Plan; 2 Codex challenge rounds, final verdict `ready`; final review lens1 1 P1 (the gate severe, accepted by the user) and 1 P2, lens2 none, lens3 1 P2, both P2s remediated.
