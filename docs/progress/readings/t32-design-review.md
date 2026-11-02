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

### Intent

| Source (session `d8336a76`) | Requirement | Owner |
| --- | --- | --- |
| User, line 55: "the values being written to the sinks would modify the sink's value" | writes modify their target | T32 goal; F01 (bus), F02 (memory) |
| User, line 365: "It feels like that should be evolvable" | heritable memory retention | F02 |
| User, line 497: "New track T32 (Recommended)" | new track | T32, master entry |
| User, F1 answer: "Add every time" | every dispatch adds, a revisit included | F01 and F02 criteria; track notes |
| Assistant proposals | two rows, founder retention 0, votes, parameters and router gates unchanged, ordering first among remaining mechanisms | labelled in the track notes and master note |
