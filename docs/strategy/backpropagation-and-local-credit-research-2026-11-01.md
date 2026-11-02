# Backpropagation and local credit assignment in the Petri brain

**Date**: 2026-11-01
**Question**: What place could backpropagation, or what it does, have in the
Petri brain? Petri learns within a lifetime through per-edge plasticity
(T25) and reward-modulated three-factor updates (T31), and across lifetimes
through mutation and selection. Is exact gradient descent usable, and if not,
which of its biologically plausible approximations fit, and what is missing?
**Method**: the plasticity rules, the learning gene, the outcome channels and
the graph visit read in code; the T31 and T32 roadmaps and the
[reward sources](reward-sources-research-2026-10-29.md),
[edge-groups and learning](edge-groups-and-learning-design-2026-10-13.md) and
[additive sink writes](additive-sink-writes-research-2026-11-01.md) notes
re-read for what they already cover; eleven web passes; seven primary
sources read in the cited sections or abstracts; two claims taken from
secondary sources and labelled so. A research note for placement, not a
design: no row, spec or lab follows from it unasked. Corrected the same day
after an adversarial review of T11.F05 and T11.F06 (Codex and Claude, fixed
`adhoc-plan` brief): the trace is a Hebbian correlation rather than the
derivative or release record the cited estimators need; a prediction target
is separate from the settle one algorithm uses; mesh self-loops iterate
within a tick.

## Summary

Backpropagation's principle is that credit reaches a component only through
paths on which the output is sensitive to that component. That principle is
what Petri needs, and T32 restores it on the forward side (the
[additive sink writes note](additive-sink-writes-research-2026-11-01.md),
section 3). Backpropagation's mechanism fails every Petri constraint: it
needs a target to compare outputs against, differentiable operations through
the whole path, and weight transport, which has no natural analog.

The biologically plausible line of work that replaces it ends at a
three-factor rule: a local eligibility trace, a broadcast reward, a baseline
subtracted from that reward, and stochastic activity that explores, with the
trace defined so that it measures the explored variation (a local derivative
in e-prop, a release or failure against its probability in Seung's rule).
Petri has a trace and the reward today, and T31.F02 adds the baseline. Two
things are missing: the exploration, and a credit rule matched to it.
Cognition has no randomness and no noise input, and Petri's trace
accumulates a Hebbian pre/post correlation, so the rule is reward-modulated
Hebbian correlation, not an estimate of the reward gradient.

The candidate this note places, without designing it, is heritable
per-synapse transmission noise: the natural analog Seung (2003) names for
exactly this role, "in analogy to the way that genetic mutation is utilized
by Darwinian evolution." Noise alone would only explore; it becomes a
gradient estimator only together with a trace that records it. A prediction
target, such as the creature's own next sensor reading, is a separate
question from the algorithm that learns from it (section 3.3).

## 1. What Petri has today

- **The update law.** `three_factor(w, eta, signal, trace, clamp)` computes
  `w + eta · signal · trace` within the edge's clamp
  (`crates/v3-core/src/runtime/plasticity/rules.rs`). The trace accumulates
  the Hebbian rule's activity without the learning rate (`activity`, same
  file). The rules are `Classic`, `Oja`, `AntiHebb` and `Covariance`, the
  last with a fixed 0.5 centre (`crates/v3-core/src/genome/learning.rs`).
- **The reward.** Four outcome channels, `EnergyDelta`, `ActionSuccess`,
  `DamageDelta` and `OffspringSuccess`, each one scalar per creature per
  tick (`crates/v3-core/src/contracts/brain_io.rs`,
  `crates/v3-core/src/simulation/outcomes.rs`). There is no target per
  output.
- **The baseline.** None today. T31.F02 subtracts a running expectation
  with a heritable tracking rate per learner; T31.F06, a user decision after
  F02's reading, would centre the Hebbian term.
- **Exploration.** None. No module under `crates/v3-core/src/runtime/`
  draws randomness, and no input key in
  `crates/v3-core/src/contracts/inputs.rs` carries noise. Activity varies
  only as the world and the creature's own state vary.
- **Settling.** A graph visit evaluates once: `graph_relax_iters` increments
  once per entered visit (`crates/v3-core/src/runtime/cgp/execute.rs`). There
  is no relaxation to a steady state inside a visit. The graph relaxed up to
  15 passes per visit until T11.F06 (2026-09-06) replaced it with one ordered
  evaluation: relaxation stepped stateful nodes on every pass, so they raced
  to their fixed point within one tick, let a disconnected oscillator force
  every visit to the pass cap, and made a self-loop count relaxation passes
  instead of ticks (T11.F05 fixtures D1 to D3). The counter kept its name with
  the new meaning. Iteration within a tick still exists one level up: since
  T19.F02 a mesh node may revisit itself on its committed state, bounded by
  the per-pass hop cap and paid through the hop ramp. What Petri lacks is
  learning gated on a settle; weights update on every visit. T11.F06 declined
  bounded relaxation as a clock option, not as a settle for learning, which
  no spec has considered.
- **Lamarck or Baldwin.** `Learning.lamarckian` is a heritable gene per
  learnable number: when true, offspring inherit the learned value, else
  they start from the genomic birth value (`genome/learning.rs`). Mutation
  draws it at enable and flips it with its own operator
  (`toggle_hebbian_lamarckian_in_def`,
  `crates/v3-core/src/mutation/graph/hebbian.rs`). Each lineage chooses.

## 2. Criteria

A candidate is scored on: a nameable natural analog; locality (a synapse
sees only its pre and post activity and a broadcast signal); tolerance of
non-differentiable operations (`Threshold`, `GreaterThan`, `Select`, the
vote commit against bars), loops and discrete actions; determinism, or
seeded determinism, which the reproducibility rule allows; where its target
comes from (external, self-supplied or none); heritable parameters; and the
energy rule.

## 3. Options

| Option | Fit | Deciding fact |
| --- | --- | --- |
| Exact backpropagation or BPTT | Out | No target; the commit and logic nodes are not differentiable; weight transport (Lillicrap et al. 2016) |
| Feedback alignment (Lillicrap et al. 2016) | Out | The error is `y* − y` against a target; Petri's outcomes are scalars |
| e-prop, reward-based (Bellec et al. 2020) | Out for now | Needs stochastic action sampling and a critic |
| Predictive coding (Whittington and Bogacz 2017) | Far future | Its weights update after a settle no visit performs, and Petri has no predictor; the target it learns from could come from future sensors without it |
| Gradient training of the plasticity itself (Backpropamine) | Covered | Petri's outer loop is evolution; see the reward sources and weight-decay notes |
| Three-factor trace, reward and baseline | Have, plus T31.F02 | `three_factor` and the planned expectation; the trace is a Hebbian correlation |
| Exploration noise and a matched trace | Missing | Frémaux and Gerstner 2016, section 5.1; Seung 2003 |

### 3.1 Exact gradient descent is out

Lillicrap et al. (2016) state the core objection: backpropagation multiplies
errors by the transpose of the forward weights, so each neuron needs
knowledge of downstream synapses, "the weight transport problem." It also
needs a target and a differentiable path. Petri has four scalar outcomes, and
a vote commit against bars has no useful derivative.

### 3.2 Feedback alignment and e-prop need what Petri lacks

Feedback alignment replaces the transpose with "a matrix of fixed random
weights," and "the weight matrices in the forward pathway evolve to align
with those in the feedback pathway." Its error is the target minus the
output, "y*–y=Tx−y"; the setup is supervised. Its Discussion notes errors
could come from prediction mismatches "rather than requiring an external
teacher," which is the predictive-coding route of section 3.3.

e-prop factors the gradient into a learning signal times an eligibility
trace computed locally and forward in time, and it "approximates the
performance of BPTT," learning more slowly. Its reward-based form uses an
actor-critic, the agent "chooses action k with probability" given by a
softmax, and "the learner needs to explore its environment" (Bellec et al.
2020). Petri has none of the three: its trace is a Hebbian pre/post
correlation rather than e-prop's local derivative of a neuron's output with
respect to the weight, and it has no stochastic action choice or critic.

### 3.3 Predictive coding: a target source and a learning algorithm

In Whittington and Bogacz (2017), prediction-error nodes encode "the
difference between the activity on a given level and that predicted by the
higher level"; the weight change "is proportional to the product of
quantities encoded on these levels," which is local and Hebbian; and under
stated conditions the weight changes "converge to those in the
backpropagation algorithm." Weights update only "once the network has
reached its steady state." That model receives its output sample during
training; settling is how it infers and assigns credit, not where the sample
comes from. Two questions are therefore separate. Where a vector target
could come from: the creature's own next sensor reading, which the world
supplies a tick later whatever the learning rule. How a rule would learn
from it: this model needs a settle no visit performs, and the T31 roadmap
records that novelty "needs a predictor Petri lacks." Prediction is placed
here as the long route, not proposed.

### 3.4 The three-factor rule is where the line of work ends

Gerstner et al. (2018) define the rule: a pre/post flag that "leads to a
weight change only if an additional factor is present while the flag is
set," with the third factor "reward minus expected reward," and evidence of
traces decaying over about 1 s in striatum and 5 to 10 s in cortex. Policy
gradient methods can be written as three-factor rules, and "eligibility
traces appear naturally in the formulation of the problem of reward
maximization."

Frémaux and Gerstner (2016) give the two conditions under which such a rule
follows the reward:

- **A matched baseline.** "if the baseline b in Equation (7) is different
  from the mean reward, the learning rule does not function properly as a
  reward-based learning rule" (section 4.3); with positive rewards and no
  subtraction, there is "a downward drift of all synaptic weights." T31.F02
  supplies this.
- **Exploration.** "In any single trial, stochasticity of the postsynaptic
  neuron is needed to make the agent explore different actions" (section
  5.1). Nothing in Petri supplies this.

Miconi (2017) shows the shape in a recurrent network trained only by
delayed rewards: each synapse accumulates a supralinear function of the
presynaptic output times the postsynaptic fluctuation (activation minus its
running average), and the trace is multiplied by the reward prediction error
`R − R̄`. Neurons receive random perturbations, uniform in [−0.5, 0.5], at a
mean rate of 3 Hz. The paper attributes the rule's success to the
nonlinearity ("simply using the identity function fails to produce
learning") and to post-perturbation effects; it does not state that the rule
fails without perturbations, so it is cited for the shape, not for the
noise claim. It also records that plain node perturbation "is non-Hebbian
(since it multiplies two types of inputs, rather than pre- and post-synaptic
activities)."

### 3.5 The missing ingredient has a natural analog

Seung (2003) proposes that "the randomness of synaptic transmission is
harnessed by the brain for learning, in analogy to the way that genetic
mutation is utilized by Darwinian evolution." Hedonistic synapses change
their probabilities of vesicle release or failure, "depending on which
action immediately preceded reward," and so learn "by computing a stochastic
approximation to the gradient of the average reward" (abstract).

Petri does the mutation half of that analogy between generations and none
of the synaptic half within a lifetime. A heritable per-synapse transmission
noise (release failure or jitter, seeded from the run's draws) is the
candidate this note places. In Seung's rule the trace "is a record of the
synapse's recent actions": it "jumps upward by 1 − p with every release and
downward by p with every failure and otherwise decays exponentially," and
plasticity is "driven by the product of the eligibility trace e(t) and the
reinforcement signal h(t)," acting on the release probability (Figure 1).
Petri's Hebbian trace records no release or failure, so noise placed under
today's trace would explore without estimating a gradient; a design would
bring the matched trace with it. Seeded noise keeps runs reproducible, which
is what the determinism rule asks; it would move drift fingerprints and any
assertion that depends on identical cognition, which a spec would have to
predeclare. Whether it pays for itself in a deterministic, evolved mesh is
untested (section 5).

## 4. Learning and evolution already interact

Hinton and Nowlan (1987): "Learning alters the shape of the search space in
which evolution operates," and learning organisms can evolve faster "even
though the characteristics acquired by the phenotype are not communicated to
the genotype." Petri lets each learnable number choose: the `lamarckian`
gene inherits the learned value, its absence keeps the Baldwinian form. The
evolutionary outer loop is itself a gradient estimator of a kind: the
evolution strategies of Salimans et al. (2017) estimate the reward gradient
from random parameter perturbations (secondary, from the authors' summary).

## 5. Open uncertainty

- No study found tests exploration noise in a deterministic evolved mesh
  with a vote commit. Whether noise helps learning or only costs fitness is
  empirical.
- World-driven variation may do some of the exploration: inputs change from
  tick to tick, so post activity fluctuates without injected noise. Those
  fluctuations follow the world rather than the creature's choices, so they
  are not the exploration the theory needs, but how much of the gap they
  close is unmeasured.
- Lillicrap, Santoro, Marris, Akerman and Hinton (2020), "Backpropagation and
  the brain," the field's review, was not read in full; this note does not
  rely on it.
- The predictive-coding route is placed from two papers; a design would need
  a full read of the predictive-processing literature first.

## Sources

Primary, read in the cited sections or abstracts:

- Frémaux, N. and Gerstner, W. (2016). Neuromodulated Spike-Timing-Dependent
  Plasticity, and Theory of Three-Factor Learning Rules. Frontiers in Neural
  Circuits 9:85. Sections 4.2, 4.3 and 5.1.
  https://pmc.ncbi.nlm.nih.gov/articles/PMC4717313/
- Gerstner, W., Lehmann, M., Liakoni, V., Corneil, D. and Brea, J. (2018).
  Eligibility Traces and Plasticity on Behavioral Time Scales. Frontiers in
  Neural Circuits 12:53. https://pmc.ncbi.nlm.nih.gov/articles/PMC6079224/
- Lillicrap, T. P., Cownden, D., Tweed, D. B. and Akerman, C. J. (2016).
  Random synaptic feedback weights support error backpropagation for deep
  learning. Nature Communications 7:13276.
  https://pmc.ncbi.nlm.nih.gov/articles/PMC5105169/
- Bellec, G. et al. (2020). A solution to the learning dilemma for recurrent
  networks of spiking neurons. Nature Communications 11:3625.
  https://pmc.ncbi.nlm.nih.gov/articles/PMC7367848/
- Whittington, J. C. R. and Bogacz, R. (2017). An Approximation of the Error
  Backpropagation Algorithm in a Predictive Coding Network with Local Hebbian
  Synaptic Plasticity. Neural Computation 29(5).
  https://pmc.ncbi.nlm.nih.gov/articles/PMC5467749/
- Miconi, T. (2017). Biologically plausible learning in recurrent neural
  networks reproduces neural dynamics observed during cognitive tasks.
  eLife 6:e20899. https://pmc.ncbi.nlm.nih.gov/articles/PMC5398889/
- Seung, H. S. (2003). Learning in spiking neural networks by reinforcement
  of stochastic synaptic transmission. Neuron 40(6). Abstract and Figure 1.
  https://web.stanford.edu/class/cs379c/archive/2015/calendar_invited_talks/articles/SeungNEURON-03.pdf
- Hinton, G. E. and Nowlan, S. J. (1987). How Learning Can Guide Evolution.
  Complex Systems 1. Abstract.
  https://www.cs.toronto.edu/~hinton/absps/evolution.htm

Secondary:

- Salimans, T. et al. (2017). Evolution Strategies as a Scalable Alternative
  to Reinforcement Learning. Via the authors' summary.
  https://openai.com/index/evolution-strategies
- Williams, R. J. (1992). Simple statistical gradient-following algorithms
  for connectionist reinforcement learning. Machine Learning 8. The baseline
  result via https://arxiv.org/pdf/1301.2315
