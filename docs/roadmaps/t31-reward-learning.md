# T31 — Reward Learning

**Status**: In Progress
**Last updated**: 2026-12-08
**Master**: [Program Roadmap](../roadmap.md)

## Goal

A reward-modulated learner learns from outcomes measured against what it has
come to expect and can listen to anything the creature senses, what it ate
among it, or a reward its own brain computes, and an observer can see which
rewards evolution keeps.
Evidence, candidates and sources:
[reward sources note](../strategy/reward-sources-research-2026-10-29.md);
review: [T31 design review](../progress/readings/t31-design-review.md).

## Track Success Criteria

- [ ] The learning census reports reward-modulated learners, edge and scale learners both, per reward source and per surface (each outcome channel, then input and node sources as they land), so the share of each source can be read across a run.
- [ ] Every outcome channel reaches the update law as its signal minus a running expectation whose tracking rate is heritable per learner, with the energy and damage channels on the creature's energy scale; no global time constant or fixed scale constant is added.
- [ ] An introspection sensor reports the energy a creature ate last tick, apart from its other energy flows, on the creature's energy scale; any node can declare it like any other sensor.
- [ ] A reward-modulated learner can take any input its backend declares (introspection, outcomes, votes, world sensors) or any shared-memory slot as its reward source, addressed and read as an edge reads its source, with a heritable per-learner switch deciding whether the signal passes through the expectation.
- [ ] A reward-modulated learner can name a compute node as its reward source under the same switch; every compute-node edit keeps the reference on its node or drops it.

## Executable Features

- [x] **T31.F01 — Which Reward Each Learner Listens To** — Depends on: None
  - Goal: An observer can read, per outcome channel and per surface, how many reward-modulated learners the population carries and whether each channel's share grows or shrinks over a run.
- [x] **T31.F02 — Reward Against Expectation** — Depends on: T31.F01, T30.F17, T30.F19, T30.F21, T30.F22, T30.F23, T30.F24
  - Goal: Phasic dopamine against a tonic baseline: a creature's synapses change when an outcome is better or worse than that synapse has come to expect, at a pace each lineage evolves, rather than on every raw gain or loss.
- [ ] **T31.F03 — The Taste of a Meal** — Depends on: T30.F17, T30.F19, T30.F21, T30.F22, T30.F23, T30.F24, T30.F27
  - Goal: Taste and a full gut: a creature senses how much it just ate, apart from everything else its body spent, and can use that sense for anything, a vote, a memory or a reward.
- [ ] **T31.F04 — Rewards From What the Creature Senses** — Depends on: T31.F02, T31.F03
  - Goal: Learned cues: a synapse can take anything the creature senses or remembers as its reward, so a full belly, the smell of food or a value the brain wrote to memory can come to reinforce what led to it.
- [ ] **T31.F05 — Rewards From a Neuron** — Depends on: T31.F04
  - Goal: Modulatory neurons: a synapse can learn from a signal one of the creature's own neurons computes, so rewards such as relief from hunger or a surprise can evolve from what the creature senses.
- [ ] **T31.F06 — Centered Hebbian Trace** — Depends on: T31.F02, T30.F27
  - Goal: A synapse remembers how much more or less its two sides fired together than usual, so a reward strengthens the pairings that stood out rather than every pairing that was merely busy.

## Notes for AI Agents

- Decisions (user, 2026-10-29, multiple choice, all the assistant's
  recommended options): the expectation's tracking rate is heritable per
  learner, not one constant per creature or channel; centering the Hebbian
  term is its own row (F06), not part of F02; whether a brain-signal source
  passes the expectation is a heritable per-learner switch, not always raw or
  always baselined; the rows form a new track rather than reopening T25.
  After the design review (user, 2026-10-29): intake gets its own row
  (F03), because no sensor separates eating from other energy flows and no
  brain-computed reward could include a meal without it; drafted first as a
  fifth outcome channel, it became an introspection sensor at the user's
  direction ("just turn that into a sensor and not bother with a special
  reward modulator"), so it serves any use and F04 makes it a reward. The user then
  asked whether creatures could evolve their own reward sources from memory
  and other introspection, and split the answer into two rows to keep
  scope small: F04 for input references, F05 for compute nodes.
- Census evidence behind the order (note §2): in the two healthy long runs
  the reward-modulated share of plastic edges falls from about 0.5 to about
  0.2 (0.5 is an unverified null: bundle draws and the enable and disable
  weights are equal, which alone does not fix the population share); that
  is consistent with selection against modulated learners but confounded by
  genome purges, and `b2a67853` held 0.5 until it collapsed. F01 exists so
  the later rows can be read against a per-channel before and after;
  `petri_tick_plastic_edges_by_source` is lone versus bundle, not the
  outcome channel.
- F01 is measurement only, with no behavior change, so it does not wait on
  the debt payers. F02 and later are new mechanisms and depend on T30.F17
  and T30.F19, the debt payers still open, per the master roadmap's rule
  that no new mechanism starts before the architecture debt is paid.
- F02's energy scale is `creature::body::energy_scale`, the denominator the
  energy sensors and `PreviousOutcome` already use (the configured reference
  or the creature's own capacity, by `SensorScale`). Whether `ActionSuccess`
  and `OffspringSuccess` need a scale beyond the expectation is the spec's
  call. The tracking rate is a stored `Learning` attribute with enable draws
  and a perturbation operator like trace decay. The expectation value is
  runtime learned state beside the trace, not genome layout; the spec states
  its own birth value and whether it is inherited, distinct from weight
  seeding and from the trace, which resets to zero at birth and is never
  captured (`runtime/plasticity/learned.rs`).
- F03 adds a `StaticIntrospectionKey`, the energy eaten last tick, read on
  `creature::body::energy_scale` like the other energy sensors. Eating
  commits in the actions phase after cognition, so the sensor is a
  tick-start snapshot of the previous tick, like `AgeTicks` and
  `PreviousOutcome`; the outcome channels and `PreviousOutcome` are
  unchanged. `EnergyConsumedThisTick` is energy spent during cognition, not
  food eaten, and `EnergyDelta` nets eating against every other flow. Which
  flows count as eaten (grazing and fruit; energy taken by predation or
  received as a gift) is the spec's call. As a reward through F04 the meal
  arrives one tick after it was eaten, so its credit to the activity that
  found it depends on the trace the learner retains: trace decay is drawn
  in 0.5 to 0.99 when modulation is enabled, but mutation and validation
  allow 0 to 1, and at 0 only later activity is credited. That is a
  tradeoff evolution sets; no decay floor is added. F03 is a new mechanism, so it waits on the debt
  payers, but not on F02.
- F04's reward source reuses `GraphSource`, the address an edge reads
  (`genome/cgp/edge.rs`): its `InputLeaf` (an input the learner's backend
  declares) and `SharedMemory` (a slot, this tick's or last tick's)
  variants, read through the same resolver an edge uses
  (`runtime/cgp/sources.rs`). Memory is not an `InputReference`, so
  `resolve_input` alone would miss it. Reusing `GraphSource` is an
  assistant proposal from the round-3 review. Because an `InputLeaf` names
  a declared input, the snapshot it needs is already assembled. The genome
  owners that follow edge sources must follow reward sources too, for
  learning on lone edges, member overrides and both bundle slots: input-use
  detection (`addressed_input_refs`, `genome/node_edit.rs`) so a
  declaration used only as a reward is not pruned, reindexing after a
  declaration is removed (`reindex_input_refs_after_removal`,
  `genome/cgp/container.rs`) so a surviving reward is not retargeted, and
  structural input-use analysis (`census_graph`,
  `genome/sensor_analysis.rs`) so a reward-only input counts as wired.
  Whether a reward-only read counts as "read" is the spec's call. F04 also adds the heritable
  expectation switch. The spec settles whether Phase 2.5 reads the value
  live or as cognition left it. F04 extends F01's census with an
  input-and-memory source category.
- F05 adds `GraphSource::ComputeNode` to the sources a reward may name.
  A neuron can already supply a reward without F05: a `WriteSlot` sink
  writes its value to a shared-memory slot (`runtime/cgp/effects.rs`) that
  an F04 reward source reads in the same tick. F05 is kept by user decision
  (2026-10-29, multiple choice "Keep F05") as a one-hop shortcut that does
  not compete for memory slots. Phase 2.5 reads the node's latest successful committed output,
  which may come from an earlier tick when visits are skipped or fail; the
  spec states the value before the node's first visit. `PreviousOutcome` is
  frozen at tick start, so a modulator built from it responds to an action's
  outcome one tick later at the earliest. The reference is a genome-internal
  link repaired inside the compute-node edit operations
  (`remove_compute_node`, `insert_compute_node`, `duplicate_compute_nodes`
  in `genome/cgp/container.rs`), which already remap edge sources, so a
  reward source is remapped beside them; a removed node drops the reference
  rather than resolving to zero like a deleted edge source. T29.F01's inheritance mapping stays for the inherited payload.
  Graph compute nodes are already private behind those operations; T30.F17
  privatizes the enclosing mesh-node collection, `CreatureGenome.nodes`,
  and is a prerequisite through the debt-first rule. Mutation picks and
  re-picks the node. Live-slice analysis (`cgp_live_compute_indices`,
  `genome/cgp_analysis.rs`), rooted at output sinks today, also roots at
  reward-source nodes, so a neuron used only as a modulator and its upstream
  inputs count as live. F05 extends F01's census with a node-source
  category.
- Whether F06 runs is a user decision after F02's reading: the census trend
  is evidence, but a falling share alone does not show the trace needs
  centering (the null is unverified and genome purges confound it). The Covariance rule's fixed 0.5 centre is today's only
  centered option.
- No new outcome channel is planned: intake is a sensor (F03), whose spec
  decides whether energy received counts; drive reduction and surprise are
  buildable through F04 and F05 from sensors, and novelty needs a predictor Petri lacks. Revisit with
  F01's per-source data.
- Literature beyond Frémaux & Gerstner (2016) was read at abstract level
  for the note; a spec owner relying on Soltoggio, Miconi or Keramati reads
  the full text first.
- F02 and F03 also depend on T30.F21 and T30.F22 (user, 2026-11-04: "Add
  F21 and F22 to the roots"), so the debt-first rule in
  `docs/roadmap.md` holds for them, and on T30.F23 and T30.F24 as a
  scheduling choice (user, 2026-11-05: "Make F23/F24 roots"); F04 to F06
  follow through F02 and F03.
