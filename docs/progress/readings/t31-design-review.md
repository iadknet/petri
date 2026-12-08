# T31 design review

Codex plan-design-review of adding T31 (reward learning) as a new track, its
master roadmap row and priority-order entries, and the cited
[reward sources note](../../strategy/reward-sources-research-2026-10-29.md)
(2026-10-29, user direction after the note). Not a feature reading.

- **Job.** One fresh read-only `codex exec` job (`gpt-6.1-sol`, effort
  `high`) through `scripts/codex-review track-design`, all six checks,
  coverage and Intent, over `docs/roadmaps/t31-reward-learning.md`,
  `docs/roadmap.md` and the note, with an intent export of the session that
  set the requirements (user, assistant and multiple-choice text, without
  tool output).
- **Source.** User, 2026-10-29: "I wonder if we could expand on the list of
  reward_sources", then "brainstorm how we want to build those into a set of
  features/track" and "Draft T31".

## Coverage

| Check | Verdict | What was examined | Findings or why clear |
| --- | --- | --- | --- |
| C1 Code decomposition | finding | `Learning`, `LearningLayout`, `InheritanceMapping`, graph edit primitives, runtime learners, census and export ownership | F3 |
| C2 Task decomposition | clear | Rows F01–F04 as drafted, T30.F11/F17/F19, the feature eligibility rule | Measurement lands alone; mechanism rows cover both open debt payers; the conditional row is stated |
| C3 Domain boundaries | finding | `docs/architecture.md` §§1–4 against F02's state placement | F2 |
| C4 Premises | finding | Intent export, note, sensor resolution, outcome accumulation, committed outputs, learning lifecycle | F1, F4, F5 |
| C5 Larger design flaw | clear | `89ce470c7`, `4746b32c8`, `e8bf8181c`, `3b3d8f8af`, `8f9c115c9` | No independently supported step-back |
| C6 Workarounds | finding | Graph-source remapping, seed mappings, dangling-source semantics, T30.F11/F17 markers | F3; existing marked debts have prerequisite payers |

## Findings and dispositions

Row numbers in the findings are the reviewed draft's; the intake row was
inserted as F03, so the reviewed F03 and F04 are now F04 and F05.

| ID | Severity | Finding | Disposition |
| --- | --- | --- | --- |
| F1 | P1 (C4) | The note called intake buildable through the node source from `EnergyConsumedThisTick`, which measures energy spent during cognition (`contracts/inputs.rs`), not food eaten; `EnergyDelta` nets eating against every flow | Upheld, verified in code. User, 2026-10-29, multiple choice "Add an Intake channel row": new row T31.F03 adds an intake outcome channel, which `PreviousOutcome` exposes to the brain; the node-source row depends on it. The note's claim is corrected |
| F2 | P1 (C3) | F02 put the expectation "in the learning layout beside the trace, with the same birth, inheritance and Lamarckian rules"; the layout is genome analysis, traces are runtime state that resets to zero at birth and is never captured (`runtime/plasticity/learned.rs`) | Adopted: the expectation is runtime learned state, its rate a stored `Learning` attribute, and the spec states its birth value and inheritance apart from weight seeds and traces. No architecture edit needed |
| F3 | P2 (C1, C6) | F03 repaired the node reference through T29.F01's inheritance mapping, which maps learner-value origins for the inherited payload and leaves an input-less node's origin row empty; compute references already move inside `remove_compute_node`, `insert_compute_node` and `duplicate_compute_nodes` | Adopted: the node-source row repairs the reference inside those edit operations; a removed node drops the reference; the inheritance mapping stays for the payload |
| F4 | P2 (C4) | "A one-visit lag" misstates timing: the read is the latest successful committed output, possibly from an earlier tick, and `PreviousOutcome` is frozen at tick start, so an outcome-driven modulator responds a tick later at the earliest | Adopted in the row's note and the note's candidate table |
| F5 | P2 (C4) | The note still recommended a per-creature baseline after the user chose a per-learner one | Adopted: the note's recommendation is marked superseded and links T31; the open question is removed |
| Q1 | qualification (C4) | The 0.5 neutral share is an unverified null; `energy_scale` is the reference or own capacity by `SensorScale`, not always own capacity | Corrected in the track and the note |
| Q2 | qualification (C4) | F01's census should count scale learners as well as edge learners | Adopted in the first success criterion |

## Intent

| Source quote | Reconciliation |
| --- | --- |
| User: "how do we decide what the reward is based on?" | Note §1 |
| User: "expand on the list of reward_sources… benefit… candidates" | Note §§3–6; T31 F03 (intake) and F04 (brain-computed reward) |
| User: "look at one of the 40k tick runs for real data" | Note §2, four long runs; the samples were not re-read by the reviewer |
| User answer: "Heritable per learner" | F02, criterion 2 |
| User answer: "Separate later row" | F05; its conditional withdrawal is an assistant proposal |
| User answer: "Evolvable switch" | F04, criterion 4 |
| User answer: "New track T31" | Master row, T31 |
| User answer: "Add an Intake channel row" | F03, criterion 3 |
| User: "Draft T31" | Authorizes the draft; energy scaling, expectation inheritance, reference repair, timing and priority placement are planner proposals |
| User: "Aren't we supposed to go through an adversarial review process for this?" | This review, before any commit |
| User: "Is there any way we could enable a creature to evolve it's own reward sources?  Memory values?  Other introspection sensors?" | F04 (input references, memory and introspection among them) and F05 (compute nodes) |
| User: "these should be two separate features to keep F04's scope from getting too big" | F04 and F05 as separate rows |

## Round 2

Same job and slots after round 1's dispositions and the intake row
(T31 then F01–F05). Coverage: C1 and C4 finding, C2, C3, C5 and C6 clear;
no architecture edit needed, G28 and G29 have payers.

| ID | Severity | Finding | Disposition |
| --- | --- | --- | --- |
| R2-F1 | P2 (C1) | The census contract stopped at outcome channels while the node-source row added a source outside that catalog, so node-modulated learners would vanish from the breakdown | Adopted: criterion 1 counts per reward source; each source row extends F01's census with its category |
| R2-F2 | P2 (C4) | Running or withdrawing trace centering automatically on the modulated share's direction answers nothing, since the null is unverified and purges confound it (an assistant proposal) | Adopted: whether F06 runs is a user decision after F02's reading |
| R2-F3 | P2 (C4) | The note said T30.F17 makes the compute-node operations the only writers; graph compute nodes are already private (`genome/cgp/container.rs`), F17 privatizes the mesh-node collection `CreatureGenome.nodes` | Adopted: the sentence distinguishes the two; F17 stays a prerequisite through the debt-first rule |

After round 2 the user asked whether creatures could evolve their own
reward sources from memory and other introspection, and chose to split the
answer into two rows: F04 (any input reference) and F05 (a compute node);
trace centering became F06.

## Round 3

Same job and slots over the six-row track. Coverage: C1 and C4 finding, C2,
C3, C5 and C6 clear; no architecture edit needed.

| ID | Severity | Finding | Disposition |
| --- | --- | --- | --- |
| R3-F1 | P1 (C1, C4) | F04 promised memory rewards through `resolve_input`, but memory is not an `InputReference`; it is `GraphSource::SharedMemory`, resolved separately (`runtime/cgp/sources.rs`) | Adopted, widened: a reward source is a `GraphSource` of the learner's backend, `InputLeaf` and `SharedMemory` in F04 and `ComputeNode` in F05, read by the edge resolver; an `InputLeaf` names a declared input, so perception requirements and the sensor census need no special case |

## Round 4

Same job and slots after round 3's disposition. Coverage: C1 and C4
finding, C2, C3, C5 and C6 clear; no architecture edit needed.

| ID | Severity | Finding | Disposition |
| --- | --- | --- | --- |
| R4-F1 | P2 (C1) | F04 named no declaration maintenance: `addressed_input_refs` and `reindex_input_refs_after_removal` follow edge and bundle sources only, so a reward-only declaration could be pruned and a surviving reward retargeted | Adopted: F04's note extends both owners to reward sources on lone edges, member overrides and both bundle slots |
| R4-F2 | P2 (C1, C4) | Round 3's "sensor census needs no special case" was unsupported: `census_graph` and `cgp_live_compute_indices` follow edge sources and sink-rooted slices, so reward-only inputs and modulator neurons would read as unused | Adopted: F04 extends structural input-use analysis; F05 roots the live slice at reward-source nodes too. Round 3's disposition is corrected here |

The reviewer flagged the `GraphSource` reuse as an assistant proposal with
no user acceptance in the export; the track note labels it so.

## Re-scope after commit

After T31 was committed (`45e6c3b4f`), the user asked: "Since we have to add
a reward modulator for energy eaten this tick, shouldn't we just turn that
into a sensor and not bother with a special reward modulator for that". The
user chose to replace F03's fifth outcome channel with an introspection
sensor, energy eaten last tick, which any node can declare and F04 can make
a reward. F03 no longer depends on F02; F04 depends on F02 and F03.

## Round 5 and a focused review

Round 5: the same track-design job over the re-scoped track, base
`45e6c3b4f`. In parallel, at the user's request, an `adhoc-plan` review with
the user's focus verbatim: "Are we inventing specialized machinery, when we
should be using generic machinery". Both found C1, C2, C3, C5 and C6 clear
and one shared C4 finding; the focused review found no remaining
specialized intake machinery and that a compute node cannot replace the
per-learner expectation without changing its timing and owner.

| ID | Severity | Finding | Disposition |
| --- | --- | --- | --- |
| R5-F1 | P2 (C4) | F03 claimed the one-tick-late meal reward lands inside a 0.5 to 0.99 decay window; that is the enable draw, while `MutateTraceDecay` and `Learning::in_range` allow 0 to 1, and `begin_tick` decays the trace before the reward arrives | Adopted: the note states delayed meal credit depends on the retained trace, with no decay floor |
| A1 | assistant, from the focus | Not raised by either review: a graph brain's `WriteSlot` sink already writes a neuron's value to shared memory, which F04 lets a reward read, so F05's node source duplicates a generic path | Put to the user, who chose "Keep F05"; F05's note records the memory route and that F05 is a kept shortcut |
