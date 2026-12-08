# Reward sources for modulated learning: prior art and a census read

**Date**: 2026-10-29
**Question**: A reward-modulated learner listens to one of four outcome
channels (`EnergyDelta`, `ActionSuccess`, `DamageDelta`, `OffspringSuccess`).
Would more channels help, and which candidates are worth adding?
**Method**: the outcome bank and update law read in code
(`crates/v3-core/src/simulation/outcomes.rs`,
`crates/v3-core/src/runtime/plasticity/rules.rs`,
`crates/v3-core/src/mutation/graph/{hebbian.rs,bundle.rs}`); the
`petri_tick_plastic_edges` gauge read from the production telemetry stack for
the four longest runs that carry it; one primary source read in full
(Frémaux & Gerstner 2016); three more read at abstract or summary level only,
labeled where cited. This is a scoping note, not a full literature pass: the
summary-level claims need a full-text read before any of them decides a spec.

## Summary

Adding fixed channels now is the wrong first move. Three things come first:

1. **Measure.** No census reports which channel a learner listens to.
   `petri_tick_plastic_edges_by_source` splits lone edges from bundles, not
   outcome channels, so nobody can say which of the four evolution keeps, and
   a fifth channel would be equally invisible.
2. **Calibrate.** The update multiplies a raw channel by a trace of raw
   `pre·post`. The three-factor literature subtracts the expected reward
   (`M = R − b`) and, in the worked rule, the expected Hebbian coincidence.
   Petri does neither, two channels are one-signed, and the channels share
   no scale.
3. **Let the brain compute its own modulator.** In the evolved-plasticity
   work read here the modulatory signal is a network output, not a fixed
   channel. The mesh already reads `PreviousOutcome` and the creature's
   energy, so a "reward source is this node" option lets evolution build
   drive reduction and prediction error from existing sensors. Intake is
   the exception: no sensor separates eating from other energy flows.

Fixed channels are worth revisiting only once the census shows which
existing ones are kept.

## 1. What Petri does today

Per tick, `OutcomeAccumulator::compute_signal_bank` produces four signals per
creature:

| Channel | Signal | Range |
|---|---|---|
| `EnergyDelta` | energy after minus energy before | signed, raw energy units, usually negative (metabolic burn) |
| `ActionSuccess` | succeeded ÷ attempted actions, 0 if none | [0, 1] |
| `DamageDelta` | minus damage received | ≤ 0 |
| `OffspringSuccess` | offspring spawned | ≥ 0, integer |

Each reward-modulated learner adds its rule's activity (no learning rate) to
a trace per committed visit; traces decay once per tick; Phase 2.5 applies
`w ← clamp(w + η · signal[source] · trace, ±clamp)`
(`three_factor`, `rules.rs:36`). The channel is heritable: enabling
modulation draws one of the four uniformly, and `MutateRewardSource` moves to
another (`hebbian.rs:250`, `hebbian.rs:480`). A new bundle's learning draw is
static, Hebbian or Hebbian plus modulation with equal odds
(`bundle.rs:32`).

Consequences of the raw signal:

- `DamageDelta` can only push a positive-trace weight down, and
  `OffspringSuccess` can only push it up.
- `EnergyDelta` is negative on most ticks, so it mostly unlearns whatever
  the trace recorded.
- `EnergyDelta` in raw energy units multiplies the effective rate far beyond
  `ActionSuccess` in [0, 1]. The brain's own `PreviousOutcome` read rescales
  energy to [-1, 1] (`previous_outcome_read`, `sensors/static_inputs.rs`);
  the learning rule does not.

## 2. Census: reward-modulated share in long runs

Share = reward-modulated plastic edges ÷ all plastic edges, from
`petri_tick_plastic_edges` by `petri_plasticity_learning`, sampled at about
twelve points per run.

| Run | Length (ticks) | Early share | Late share |
|---|---|---|---|
| `2c979cf5` (2026-10-22) | 264,455 | 0.49–0.58 to tick 60k | 0.17–0.26 from 77k to 188k, 0.36–0.43 after 215k |
| `c9f4700e` (2026-10-23) | 171,488 | 0.40 | 0.22–0.30 |
| `b2a67853` (2026-10-20) | collapsed near 75k | 0.48–0.59 | 0.45–0.55 to extinction |
| `c672da39` (2026-10-13, single-surface code) | 48,929 | 0.12–0.36 | 0.19 |

The neutral expectation is about 0.5, unverified: bundle births draw Hebbian and
modulated learning one to one, and the enable and disable modulation
operators carry equal weight. The two healthy long runs falling to about 0.2
is consistent with selection against modulated learners, but does not show
it: Hebbian edges per creature also fall late in `2c979cf5` (genome purges
confound the share), and `b2a67853` held 0.5 until it collapsed. Almost all
modulated edges sit on the vote surface (`2c979cf5` peak: 190,661 sink
against 7,114 compute).

Whether the decline is evolution rejecting reward learning or the
miscalibrated rule damaging carriers cannot be separated with today's
telemetry.

## 3. Evidence

### 3.1 The expected reward is subtracted (full text)

Frémaux & Gerstner (2016) write the weight change as `ẇ = M × e`, where in
R-max "M could be equal to the reward (that is, M = R) or to the reward
corrected by a bias b (that is, M = R − b)", b the expected reward (eq. 4).
In the same rule the Hebbian term is centered: "The expected number of
coincidences, ⟨H(pre, post)⟩, is subtracted" before the eligibility trace
forms. They also note the mapping from neuromodulators to roles "does not
have to be one-to-one": dopamine may carry "a mixture of 'reward compared to
expected reward' and 'novelty'", and different synapse types may read
different combinations. Novelty and surprise appear as third factors defined
relative to expectation ("novelty compared to expected novelty").

Petri's per-edge heritable channel already matches the "different synapse
types read different signals" picture; what it lacks is the expectation.

### 3.2 Evolved modulators are network outputs (summary level)

Soltoggio et al. (2007, 2008) evolved T-maze controllers with modulatory
neurons, nodes whose output gates plasticity at their targets; networks with
them enabled learned better than networks without, and the reported
advantage grew with task complexity (PhD thesis, 2008). Miconi et al.
(ICLR 2019, "Backpropamine") train networks that compute their own
neuromodulatory signal. Both are read from abstracts and search summaries;
the full texts were not available in this pass.

### 3.3 Reward as need reduction (summary level)

Keramati & Gutkin (2014) define primary reward as an outcome's predicted
reduction of the distance between an internal state and its setpoint, so the
same meal is worth more to a hungry animal, and link it to hypothalamic
modulation of dopamine. Read at abstract level.

## 4. Candidates

| Candidate | Natural analog | Assessment |
|---|---|---|
| Per-channel census label | measurement | Prerequisite for every option below. |
| Baseline per channel (reward minus running expected reward), common scale | tonic versus phasic dopamine, reward prediction error | Fixes the one-signed channels and the unlearning drift; §3.1. The baseline's time constant could be heritable per learner. |
| Reward source = a compute node's output | dopaminergic neurons are neurons, driven by body-state signals | Subsumes drive reduction and surprise, not intake; no invented sensor; reads the node's latest committed output, and an outcome reaches it through `PreviousOutcome` one tick later at the earliest. |
| Intake (energy eaten this tick) | taste reward | Real gap: eating is buried in `EnergyDelta` with metabolic burn, and no sensor exposes it (`EnergyConsumedThisTick` is energy spent during cognition, not food eaten). Not buildable through the node source today; T31.F03 adds it as a sensor. |
| Energy received from another creature | allofeeding | Rare (T27 giving); little signal. |
| Homeostatic drive reduction | hunger-gated reward | A fixed setpoint is a fixed amount; buildable through the node source instead. |
| Novelty or surprise | acetylcholine, phasic dopamine | Needs a prediction Petri lacks; only through the node source. |
| Collision or blocked move | pain | Already inside `ActionSuccess`. |

## 5. Recommended order

1. Census: the outcome channel as a label on the plastic-edge gauge (and the
   learning census), both surfaces.
2. Calibration: subtract a running baseline per channel and put the
   channels on one scale before they reach `three_factor` (superseded in
   part: the user chose a baseline per learner with a heritable tracking
   rate, recorded in [T31](../roadmaps/t31-reward-learning.md)); decide
   separately whether the Hebbian trace term is centered. Re-read the share
   trend against §2.
3. Intake sensor: the energy eaten last tick as an introspection sensor,
   usable for any purpose and, through step 4, as a reward (added after the
   [design review](../progress/readings/t31-design-review.md); first drafted
   as an outcome channel, made a sensor at the user's direction).
4. Brain-signal sources: a reward source addressed like an edge's source,
   first a declared input or a shared-memory slot, then a compute node, with mutation operators to pick and re-pick them (split
   into two T31 rows at the user's direction).
5. Other fixed channels: only with per-channel data in hand.

## 6. Remaining uncertainty

- Whether the late-run decline is selection against modulated learners, a
  genome-size purge, or rule damage (§2).
- Whether a node-output modulator evolves to anything useful in Petri's
  worlds, or stays silent like most mesh structure; no probe was run.
- The §3.2 and §3.3 claims rest on abstracts and summaries.

## Sources and how they were read

- Frémaux, N. & Gerstner, W. (2016). Neuromodulated spike-timing-dependent
  plasticity, and theory of three-factor learning rules. *Frontiers in Neural
  Circuits* 9:85. [PMC](https://pmc.ncbi.nlm.nih.gov/articles/4717313/).
  Full text read from the publisher PDF.
- Soltoggio, A., Dürr, P., Mattiussi, C. & Floreano, D. (2007). Evolving
  neuromodulatory topologies for reinforcement learning-like problems.
  [EPFL](https://infoscience.epfl.ch/record/104730). Abstract level.
- Soltoggio, A., Bullinaria, J., Mattiussi, C., Dürr, P. & Floreano, D.
  (2008). Evolutionary advantages of neuromodulated plasticity in dynamic,
  reward-based scenarios. Artificial Life XI.
  [EPFL](https://infoscience.epfl.ch/record/121548). Abstract level; PhD
  thesis [EPFL](https://infoscience.epfl.ch/record/137284) abstract level.
- Miconi, T., Rawal, A., Clune, J. & Stanley, K. O. (2019). Backpropamine.
  ICLR 2019. [arXiv](https://arxiv.org/abs/2002.10585). Abstract level.
- Keramati, M. & Gutkin, B. (2014). Homeostatic reinforcement learning for
  integrating reward collection and physiological stability. *eLife*
  3:e04811. [eLife](https://elifesciences.org/articles/04811). Abstract
  level.
- Census: Prometheus on the production telemetry stack, 2026-10-29,
  `petri_tick_plastic_edges` and `petri_tick_population` by
  `petri_run_id`.
