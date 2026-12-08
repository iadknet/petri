# Additive sink writes: prior art and the backpropagation link

**Date**: 2026-11-01
**Question**: Every graph sink writes its weighted sum as an absolute value:
`output_slots[s] = value`, `shared_memory[s] = value`,
`action_params[f] = value` (`crates/v3-core/src/runtime/cgp/effects.rs`). A
second hop that writes the same target replaces the first hop's work. Should a
sink write be a delta on the target instead, and what does the literature say
about additive composition versus last-writer-wins?
**Method**: the effect pass, vote staging and the first graph spec read in code
and git history (`919af00e1`, `61950c75e`, `bab8e7a89`, `85b2764b7`,
`925a5441f`); the 2026-09-20 action-selection review re-read for its vote and
parameter rulings; six web passes; five primary sources read in the relevant
sections with verbatim quotes; five claims taken from secondary sources and
labelled so. Research time was proportionate to a reversible runtime change: a
scan, not the 47-source depth of the weight-decay note.

## Summary

Overwrite dates to the first CGP graph spec (2026-03-10), which states
`output_slots[slot] = wsum` with no argument for or against. Every later
surface inherited it: T19.F03 chose per-node replacement for votes with a
stated reason, T11.F27 made parameters last-write-wins, and the T30.F12
refactor only removed guards. Votes already add across nodes, so the sinks
that can lose upstream work are the bus (`CustomOutput`), shared memory
(`WriteSlot`) and action parameters: a write erases an earlier node's write
to the same slot unless something read it first. The live average is about
5.5 hops over 2.7 passes per tick (T30.F17 gate readings); how often two nodes
write the same slot has not been measured, so that overwrites shape what
evolves is a hypothesis.

The literature treats additive composition as the rule and names the failure
mode of overwrite. A transformer's residual stream is a sum every layer adds
to; residual networks exist because stacked layers could not even learn to
pass a value through unchanged; residual blocks can be deleted with graceful
loss where plain layers cannot; NEAT inserts structure so that function is
preserved at insertion; and linear GP calls a register written then
overwritten before any read a *structural intron*, dead code by construction.

Recommendation: a sink write becomes a delta on the bus, and on shared memory
with a per-slot leak toward zero; vote revisits keep the documented
replacement rule; action parameters split by field (categorical fields keep
overwrite, continuous fields may add) and stay as they are until something
reads them. The operation is add only.

## 1. What overwrites today

| Sink | Today | Lifetime | Loses upstream work? |
| --- | --- | --- | --- |
| `CustomOutput(s)` (bus) | `output_slots[s] = v` | the copy carried to downstream hops; zero at hop 0 | yes, the main case |
| `WriteSlot(s)` | `shared_memory[s] = v` | persists across ticks | yes |
| `ClearSlot(s)` | `shared_memory[s] = 0` | explicit reset | by design |
| `RouterGate(slot)` | `route_gates.scores[slot] = v` | fresh per visit (`RouteGateMap::default()`) | no: nothing to lose |
| `ActionVote(sink)` | node contribution `= v`; pass vote re-summed over nodes' latest | cleared per pass | no across nodes; a revisit replaces that node's own entry |
| `ActionParam(field)` | `action_params[f] = v` | zero at tick start, kept across passes | yes, and nothing reads the surface (`InputReference` has no params variant) |

Within one node each target has one sink, so "add versus overwrite" only
differs in what the target held *before* the node ran.

## 2. Prior art

### 2.1 Primary sources, read

- **Elhage et al. 2021**, *A Mathematical Framework for Transformer
  Circuits*, "Virtual Weights and the Residual Stream as a Communication
  Channel": "The residual stream is simply the sum of the output of all the
  previous layers and the original embedding." Layers "'read' their input
  from the residual stream (by performing a linear projection), and then
  'write' their result to the residual stream by adding a linear projection
  back in." The sum lets one "think of implicit 'virtual weights' directly
  connecting any pair of layers (even those separated by many other
  layers)." Some heads and neurons "may perform a kind of 'memory management'
  role, clearing residual stream dimensions set by other layers" by writing
  the negative of what they read; "layers can send different information to
  different layers by storing it in different subspaces"; and "we should
  expect residual stream bandwidth to be in very high demand!"
  *Petri reading*: the bus is a residual stream. Add is the composition rule;
  `ClearSlot` and a read-at-−1 edge are the memory management, so deletion
  stays expressible without an overwrite primitive.
- **He et al. 2015**, *Deep Residual Learning*, Introduction and §3.1: "adding
  more layers to a suitably deep model leads to higher training error", "not
  caused by overfitting"; "the solvers might have difficulties in
  approximating identity mappings by multiple nonlinear layers"; "it would be
  easier to push the residual to zero than to fit an identity mapping by a
  stack of nonlinear layers"; "Identity shortcut connections add neither extra
  parameter nor computational complexity."
  *Petri reading*: under overwrite, a second hop that wants to keep the first
  hop's value must re-derive it (read the slot, write it back). Under add,
  keeping it costs nothing, and a hop that contributes nothing is neutral.
- **Veit, Wilber and Belongie 2016**, *Residual Networks Behave Like Ensembles
  of Relatively Shallow Networks*, §3 and §4.1 to §4.3: a residual network
  "can be seen as a collection of many paths of differing length";
  "deleting individual modules from residual networks has a minimal impact on
  performance" while "deleting any layer in VGG reduces performance to chance
  levels"; deleting more modules "increases error smoothly"; "most of the
  gradient in a residual network with 110 layers comes from paths that are
  only 10-34 layers deep."
  *Petri reading*: the robustness profile to expect from lesion probes after
  the change is smooth loss per deleted node instead of a cliff. A reading to
  predeclare, not a promise.
- **Continuous-time recurrent neural network**, the standard equation
  `τ_i ẏ_i = −y_i + Σ_j w_ji σ(y_j − Θ_j) + I_i(t)`, applied in evolutionary
  robotics (Wikipedia, *Recurrent neural network*, continuous-time section;
  the model Williams and Noble trace to Beer 1995, secondary).
  *Petri reading*: shared memory under add needs the `−y_i` term. A per-slot
  leak toward zero is the leaky integrator, the standard evolved-controller
  memory, and the same shape as the per-edge retention in the weight-decay
  note.
- **Linear genetic programming** (Wikipedia, citing Brameier 2003, Brameier
  and Banzhaf 2007): "the existence of structurally noneffective code
  (introns)" distinguishes LGP from tree GP; "a simple intron removal
  algorithm exists"; an instruction is "non-effective or an intron" when "it
  does not impact the output register." Sotto, Rothlauf and López-Ibáñez
  2022 (abstract) test whether such introns serve as evolutionary memory,
  preserve diversity, allow neutral search and feed growth, and report that
  removing or randomising them each generation did not reduce performance.
  *Petri reading*: a bus write overwritten before any read is a structural
  intron, and so is the computation that feeds only that write. LGP treats that as a representational property with a
  name, which is why overwrite semantics are not flagged as a defect in that
  field. Petri's complaint is different: not dead code, but live code that
  cannot compose.

### 2.2 Secondary sources

- **NEAT add-node** (Stanley and Miikkulainen 2002, via a 2021 preprint and
  the pyneat documentation quoting it): the split connection is disabled, "the
  weight of the new neuron's incoming connection is set to 1, and the weight
  of the connection that was split is inherited by the new neuron's outgoing
  connection." New structure enters near-neutrally. Under overwrite a new
  sink edge on a later hop is a replacement, the opposite of near-neutral.
- **Fisher's geometric model and Orr 1998** (via Matuszewski, Hermisson and
  Kopp 2014): infinitesimal mutations have a 50% chance of improving fitness,
  the chance falls quickly with effect size, and the distribution of fixed
  adaptive effects is approximately exponential. Additive writes make a new
  sink edge a small-effect mutation.
- **Counter-evidence**: a Chalmers master's thesis on growing networks with
  function-preserving mutations found that on its three hardest problems the
  ablated variant with random initialisation did better. Neutral entry is not
  automatically good; the pressure to use the entered structure still has to
  exist. One small study.
- **No measurement found** of how skip connections change a mutation-based
  fitness landscape. The Fisher and Orr argument above is an inference.

### 2.3 Local evidence

- `docs/strategy/mesh-action-selection-review-2026-09-20.md` line 114 chose
  per-node replacement for votes "from the adversarial review", so that "two
  nodes add and a node revisited in a cycle re-judges rather than piles up";
  §7.3 and §7.4 ground it in Maes 1989 (winner reset so a module cannot fire
  repeatedly; habituation as the loop cure) and Usher and McClelland 2001
  (accumulators restart when the evidence changes, nothing resets within a
  trial). Line 228 keeps parameters as an overwrite surface because "additive
  parameters have no meaning".
- The first graph spec (`919af00e1`, 2026-03-10) states the write rule and
  gives no reason. No later document argues for bus overwrite.

## 3. The backpropagation link

Petri has no backpropagation and an additive sink is a forward-pass
composition rule, not a learning rule. The connection is credit assignment.
Gradient descent and selection both need the output to be sensitive to the
component being changed. When a write is overwritten before any node reads
it, a change confined to the path feeding that write has exactly zero effect
on the vote, so no gradient and no fitness difference can see it. The node's
other sinks (votes, routes, memory) keep their effect, and a node that reads
the value before overwriting it carries its influence on. Residual
connections were introduced because stacked layers blocked that sensitivity
(He et al.), and the signal in a trained residual network travels through the
short additive paths (Veit et al.). Evolution meets the same wall: a mutation
confined to the path feeding an overwritten, unread write has no fitness
signal. Petri's own learning is local plasticity (T25 edge learning, T31
reward sources) with the same precondition: today a learned change on edges
that feed only such a write adjusts a value nobody reads. How often that
happens in evolved genomes is unmeasured, so the benefit is a hypothesis.

## 4. Decisions

| Decision | Recommendation | Ground |
| --- | --- | --- |
| Operation | add only | multiply by a weighted sum is unstable; gain is already a `Multiply` node reading the slot; subtraction is a −1 edge from `UpstreamSlot` |
| Bus | every write adds, a revisit included (§6, user decision) | residual-stream rule; the founder is rebuilt for it |
| Shared memory | every write adds; each slot keeps a heritable fraction across a tick, replacing the world constant (§6) | CTRNN `−y/τ`; without a fade `+=` grows until the sanitized sum clamps at 1e9; `ClearSlot` stays the explicit reset |
| Vote revisit | keep replacement | the 2026-09-20 review's documented, adversarially tested choice; stacking is the unargued side |
| Action parameters | split by field; leave as overwrite until a `Params` input exists | `EatFoodType` is categorical and cannot add; `EatLeaveShare`, `ReproduceTransferFraction`, `StealEffort`, `GiveEffort` are continuous and could; nothing reads the surface, so additive writes would be blind |

## 5. Open uncertainty

- The founder leak rate for shared memory: no source gives a number; a
  sweep decides it.
- Whether lesion probes read Veit-style smooth degradation on evolved meshes
  is a prediction, not a known result.
- Whether additive bus writes change what evolves (more than one contributing
  hop per pass) is the feature's goal reading; nothing here measures it.

## 6. Corrections after the code read for T32 (2026-11-01)

Two facts found while placing the rows change §4's first draft.

- **The bus carries across passes.** It is zeroed at tick start and carried
  from the last node of one pass to the entry of the next (user decision
  2026-09-21, T19.F04 invariant 7). The founder's node 0 writes six bus
  slots on every pass, so plain `+=` doubles them on pass 2. Three rules
  were put to the user: each node's latest write counts once (the vote
  rule), every write adds, or add within a pass and clear the bus at each
  pass. The design review showed the first breaks read-and-correct
  arithmetic, since a revisit changes the slot by the difference between
  its new and old write. The user chose every write adds (2026-11-01): the
  simplest rule, counting is native, slots grow with the pass count, and
  the founder is rebuilt so its decision does not depend on how many
  passes a tick runs.
- **Memory already fades by a world constant.** `advance_shared_memory`
  (`simulation/tick.rs`) multiplies every slot by
  `1 − shared_memory_decay_rate` at tick start, production default 0.0. No
  leak is added; the world constant becomes a heritable per-slot retention
  beside the memory mask (user: "It feels like that should be evolvable"),
  and the config field retires.
- Both write paths change: graph sinks (`runtime/cgp/effects.rs`) and the
  VM's `WriteInternalPayload`, `StoreSlot` and `StoreSlotImm`
  (`runtime/vm.rs`).

The rows are [T32.F01 and T32.F02](../roadmaps/t32-brain-composition.md).

## Sources

Primary, read in the cited sections:

- Elhage, N. et al. (2021). A Mathematical Framework for Transformer Circuits.
  https://transformer-circuits.pub/2021/framework/index.html
- He, K., Zhang, X., Ren, S. and Sun, J. (2015). Deep Residual Learning for
  Image Recognition. https://arxiv.org/abs/1512.03385
- Veit, A., Wilber, M. and Belongie, S. (2016). Residual Networks Behave Like
  Ensembles of Relatively Shallow Networks. https://arxiv.org/abs/1605.06431
- Wikipedia, Recurrent neural network, continuous-time section.
  https://en.wikipedia.org/wiki/Recurrent_neural_network
- Wikipedia, Linear genetic programming.
  https://en.wikipedia.org/wiki/Linear_genetic_programming

Secondary:

- Sotto, L. F. D. P., Rothlauf, F. and López-Ibáñez, M. (2022). An Analysis of
  the Influence of Noneffective Instructions in Linear Genetic Programming.
  Evolutionary Computation. https://gpbib.cs.ucl.ac.uk/gp-html/Sotto_2022_EC.html
- Stanley, K. O. and Miikkulainen, R. (2002). Evolving Neural Networks through
  Augmenting Topologies. Evolutionary Computation 10(2). Add-node weights via
  https://arxiv.org/pdf/2103.15692
- Matuszewski, S., Hermisson, J. and Kopp, M. (2014). Fisher's Geometric Model
  with a Moving Optimum. https://pmc.ncbi.nlm.nih.gov/articles/PMC4285815
- Williams, H. and Noble, J., homeostatic plasticity in CTRNNs (Beer 1995 as
  the base model). https://eprints.soton.ac.uk/263481/1/homeostaticPlasticity.pdf
- Chalmers thesis, Efficient neuroevolution through accumulation of
  experience. https://odr.chalmers.se/items/68c55be7-09ba-45cb-bb3f-562fc6b94a89
