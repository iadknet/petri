# T32 design review

`scripts/codex-review track-design` (Codex Sol, high, read-only) on
`docs/roadmaps/t32-brain-composition.md`, `docs/roadmap.md` and the
[additive sink writes note](../../strategy/additive-sink-writes-research-2026-11-01.md),
with an intent export of the 2026-11-01 session that placed the track
(session `d8336a76`, speakers and JSONL line locators kept, tool output
omitted). Requirements live in the rows and the note; this file is evidence.

## Round 1

### Coverage

| Check | Result | Examined |
| --- | --- | --- |
| C1 Code decomposition | clear | `runtime/{mesh,types,vm}.rs`, `runtime/cgp/effects.rs`, `genome/body.rs`, `mutation/body.rs`, memory advancement |
| C2 Task decomposition | clear | F01 observable alone; F02 does not need to land with F01 |
| C3 Domain boundaries | clear | `docs/architecture.md` §§1–4; no architecture edit needed, no unpaid debt |
| C4 Premises | finding | intent export, note, founder wiring, bus lifetime, vote staging, memory decay, mutation laws: F1–F3 |
| C5 Larger design flaw | clear | `919af00e1`, `61950c75e`, `bab8e7a89`, `1ae7d1c0f`, `2395a0467`, `52fe27e78`, `925a5441f` |
| C6 Workarounds | clear | VM working copies, the previous-memory snapshot and the shared advancement helper have functional reasons |

### Findings and dispositions

| Finding | Disposition |
| --- | --- |
| F1 (P2, C4): under the proposed latest-write-per-node rule a revisit changes a slot by its new write minus its old one, so read-and-correct arithmetic breaks, and "per pass equals plain add" is false after pass 1 | Upheld. Put to the user as three rules (latest write per node, add every time, add and clear each pass); the user chose **add every time**. The rows now add on every dispatch and require the founder to be rebuilt, since its node 0 writes six slots each pass. |
| F2 (P2, C4): body scalars mutate multiplicatively, so founder retention 0 can never move; edge retention reaches 1 only through a separate operator | Upheld. F02 now requires a mutation law that reaches all of `[0, 1]` from the founder, endpoints included, and names what it reuses. |
| F3 (P2, C4): hop counts do not show two writes per slot, and an overwritten hop has zero influence only if nothing read it first | Upheld. The note and the master ordering note say "overwritten before any read"; the evolutionary benefit is stated as a hypothesis. |
| Intent: `StoreSlotImm` (`runtime/vm.rs`) is a memory write missing from F02 | Upheld; named in F02 and the note. |
| Intent: the earlier "two `+=` lines and a leak" description is superseded | Accepted: the rows record the founder rebuild, the VM path, the existing decay constant and the retention law. |
| Could not verify: the 2026-09-21 bus-carry decision against its source conversation | Accepted as documentary: recorded in the T19.F04 spec (invariant 7) and the 2026-09-20 review's revision note. |

## Round 2

Same job on the revised rows, note and this file, with the export
extended to the F1 answer. C1–C3, C5 and C6 clear; C4 two findings.

| Finding | Disposition |
| --- | --- |
| F1 (P2, C4): both backends sanitize the value before assigning it, so under add nothing bounds an accumulated target, and graph sources read the stored value while VM `LoadSlot` sanitizes on read | Upheld. F01 and F02 sanitize the sum in both backends; the track notes say why. |
| F2 (P2, C4): an overwritten write still read as an ineffective whole hop, though the node's votes, routes and memory writes keep their effect | Upheld. The note and the master ordering note restrict the claim to changes confined to the path feeding an unread overwritten write. |
| Intent: "the user accepted the recommendation without discussion" has no distinct acceptance in the export | Upheld; the track note now says the user's next turn was "draft the spec", with no separate confirmation. |

The round's assumption table confirms the F1 answer, the founder rebuild,
the existing decay, the snapshot order and the energy proposal; founder
retention 0, the row split, the ordering and the unchanged vote, parameter
and gate rules remain assistant proposals.

## Round 3 (T32.F03, 2026-11-01)

Same job on the T32 roadmap, `docs/roadmap.md` and the
[stateful clock review](../../strategy/stateful-clock-review-2026-11-01.md),
with an intent export of session `c3da422f` (the F05/F06 review turns and
the clock decision; speakers and turn order kept, tool output omitted).
The clock review itself rests on two reports on the fixed `adhoc-plan`
brief (Codex Sol and a Claude agent); their dispositions are in that note.

| Check | Result | Examined |
| --- | --- | --- |
| C1 Code decomposition | clear | `ComputeNodeKind`, graph creation, copy and kind-swap operations, `GraphRuntimeState`, graph evaluation, census ownership |
| C2 Task decomposition | finding | F01 to F03 dependencies, priority order, the D4 and E4 verification routes: F2 |
| C3 Domain boundaries | clear | `docs/architecture.md` §§1–5; no architecture edit, no unpaid debt |
| C4 Premises | finding | intent export, clock note, execution and observation routes, gate data, clock history: F1, F3 |
| C5 Larger design flaw | step-back | `1709452e7`, `3b3d8f8af`, `1ae7d1c0f`, the synthetic observation boundary |
| C6 Workarounds | clear | tick-boundary call pairs, previous-memory snapshot, VM working copies, scratch state, relaxation-era interfaces |

| Finding | Disposition |
| --- | --- |
| F1 (P1, C4): a per-node last-stepped *age* would treat the synthetic next boundary that `observe_temporal_actions` and the battery open at the same age as already stepped, so a `Tick` node's held output would read as memory insensitivity in `temporal_memory_sensitivity` | Upheld. The F03 note now specifies a stepped-this-tick marker that `begin_tick` clears; age equality decides nothing. |
| F2 (P2, C2): E4's module has only `Constant` and `Add`, so it cannot carry a stateful clock; D4's integrator cannot separate held output from held state | Upheld. The F03 note replaces the E4 companion with a new fixture (stateful operator on a plastic path: output holds, trace still adds per visit) and names an `Oscillator` or `AdaptiveGain` case. |
| F3 (P2, C4): "the viability gate reads nothing" ignores the suite's real-mutation scenario, where creation draws reach descendants | Upheld. The note restricts neutrality to founder execution with mutation off and predeclares that descendant trajectories may change; the gate runs. |
| step-back: three commits moved the graph clock (tick-start freeze, per visit, multiplied by passes) and synthetic observations open boundaries without advancing age; one documented boundary contract covering production, battery and synthetic observations, with each substrate's step and reset unit | Recorded, not acted on here. It is the clock review's step-back; the mesh execution spec is the owner and F03's spec writes the stateful row of that contract. |
| Intent: whether "heritable" also covers eligibility traces and shared-memory fading is an assistant deferral, not a user decision | Upheld as stated: the F03 notes label the deferral and the trace clock is put to the user separately. |
| Intent: the export lacks the earlier conversations behind "Add every time", retention, the new track, R2 and the multi-action requirement | Those decisions are owned by rounds 1 and 2 and the cited notes; this export covers F03 only. |

### Intent

| Source (session `d8336a76`) | Requirement | Owner |
| --- | --- | --- |
| User, line 55: "the values being written to the sinks would modify the sink's value" | writes modify their target | T32 goal; F01 (bus), F02 (memory) |
| User, line 365: "It feels like that should be evolvable" | heritable memory retention | F02 |
| User, line 497: "New track T32 (Recommended)" | new track | T32, master entry |
| User, F1 answer: "Add every time" | every dispatch adds, a revisit included | F01 and F02 criteria; track notes |
| Assistant proposals | two rows, founder retention 0, votes, parameters and router gates unchanged, ordering first among remaining mechanisms | labelled in the track notes and master note |
