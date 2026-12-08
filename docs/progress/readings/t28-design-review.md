# T28 design review

Codex plan-design-review of the T28 rows and their design note against
`docs/architecture.md` (2026-11-02, user direction before starting T28.F01:
"Yes, review T28"). The rows were placed on 2026-10-20, before
`docs/architecture.md` existed, and had not been reviewed against it. Not a
feature reading.

- **Job.** One fresh read-only `codex exec` job (`gpt-6.1-sol`, effort
  `high`) through `scripts/codex-review track-design`, all six checks,
  coverage and Intent, over `docs/roadmaps/t28-niche-construction.md` and
  `docs/strategy/interaction-features-design-2026-10-20.md` with base
  `3e0671de0^` (before T28 was placed), and an intent export of the
  2026-10-20 planning session ("Roadmap planning: phenotypes,
  communication, energy").

## Coverage

| Check | Verdict | What was examined | Findings or why clear |
| --- | --- | --- | --- |
| C1 Code decomposition | clear | Inventory, world-edit, action-cost, material-ledger and inspection responsibilities against `WorldState`, `CreatureState`, `simulation/actions/` | The concepts fit existing owners; no generic inventory framework |
| C2 Task decomposition | finding | Both rows, the note's dependency table and waves, action contracts | F1 |
| C3 Domain boundaries | finding | Handling, removal, food configuration and server publication routes | F3; no `docs/architecture.md` edit needed and no unpaid debt |
| C4 Premises | finding | Intent export, live T26–T30 rows, archived carry contracts, current code | F2 |
| C5 Larger design flaw | clear | `3ec13f958`, `7cca83acc`, `c293c8dbe`, `cdf277859`, `a2a3e3287`, `d26a6488b`, `8602941e3` | T28 extends the seams those refactors left; no step-back |
| C6 Workarounds | clear | Paint food clearing, raw world setters, shared removal settlement, catalog fixtures, barrier publication | Planned owner operations address them; qualifications below |

## Findings and dispositions

| ID | Severity | Finding | Disposition |
| --- | --- | --- | --- |
| F1 | blocking | F01 was assigned the creature-edit → publication → client-update barrier fixture, but creatures move barriers only in F02 | Fixed: the fixture moves to F02; F01 verifies the extracted `place_barrier/remove_barrier` helpers on their own |
| F2 | advisory | The design note still presents superseded instructions: fixed bite, `1.0` placement cap, T26.F01 move-cost hook, waves | Adopted (wording only): banner and inline superseded markers point to the live rows; the stale master-order sentence in the T28 notes is dropped |
| F3 | advisory | F01's food contract omits carried food when a runtime config patch lowers `max_density` | Adopted: it prevents carried food from vanishing without a ledger record in F01; the spec chooses keep, reject or a named bucket through the food owner's reconfiguration route |

Workaround qualifications for the F01/F02 specs' audits: paint's "clear
food" calls the primary-type setter only (`kernel/paint.rs:64–76`), so the
shared operation covers every type; `Simulation::remove_creature` infers
mortality from energy, so F01's administrative/biological distinction
reaches the shared settlement path rather than caller-side drop loops.

## Intent

The user's 2026-10-20 choices hold and match the rows: indexed slots with
ordinal inputs ("Keep slot index"), movable non-decaying barriers ("All
movable, no decay"), ground-only eating ("Ground only"), and building
without a prior diagnosis ("Build as planned"). The full food contract,
conservation and inspection requirements are planner and reviewer
additions, not user decisions. Unverified from this export: the initiating
five-feature request, the signal-wiring option A answer, the free-signal
ruling, and the 2026-10-27–29 dependency decisions, each recorded with its
quote in the rows. Codex corrected one assistant claim: kin affinity can be
0 for complementary tags (`sensors/reducers.rs:452–453`).
