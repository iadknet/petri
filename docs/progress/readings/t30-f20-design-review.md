# T30.F20 design review

Codex plan-design-review of adding T30.F20 (one input vocabulary) to T30,
debt G30 to `docs/architecture.md`, T30.F20 to the master priority order
before T28.F01, and T30.F20 to T28.F01's dependencies (2026-11-02, user
ruling on T28.F01's round-1 step-back). Not a feature reading.

- **Job.** One fresh read-only `codex exec` job (`gpt-6.1-sol`, effort
  `high`) through `scripts/codex-review track-design`, all six checks,
  coverage and Intent, over `docs/roadmaps/t30-core-boundaries.md`,
  `docs/roadmaps/t28-niche-construction.md`, `docs/roadmap.md` and
  `docs/architecture.md`, with an intent export of the T28.F01 session.
- **Source.** T28.F01 Codex round 1 `step-back:` R1-SB1, upheld as R2-1
  ([readings](t28-f01.md)); user, 2026-11-02, choosing "Prerequisite row
  first": "Add a new row that repairs the input vocabulary and make T28.F01
  depend on it."

## Coverage

| Check | Verdict | What was examined | Findings or why clear |
| --- | --- | --- | --- |
| C1 Code decomposition | clear | `contracts/inputs.rs`, sampling `Bucket`, input-use `Family`/`Channel`, server `InputRef`/`InputKey`, inspector label helpers | Vocabulary, sampling, census and presentation keep separate owners |
| C2 Task decomposition | finding | F20 dependency, verification and done clauses against T28.F01 and the master order | F2 |
| C3 Domain boundaries | clear | `docs/architecture.md` §§1–5 | Contracts owns vocabulary, mutation draws, readers censuses, server transport; G30 paid by F20 |
| C4 Premises | finding | Intent export, F20 done clause, T28 design note, current catalogs and history | F1; commit attribution corrected |
| C5 Larger design flaw | clear | `abebb1754`, `1223f7ce1`, `f0c0ed251`, `9b6d452e6`, `cdf277859`, `c4a471e2e`, `391af70e6` | F20 is the structural repair; no further step-back |
| C6 Workarounds | finding | A8 against sampling agreement tests, reader mirrors, server conversion, frontend maps | F1 |

## Findings and dispositions

| ID | Severity | Finding | Disposition |
| --- | --- | --- | --- |
| F1 | P1 | Done clause let the sampler's table be "checked against" the catalog, leaving a second membership edit per input | Fixed: bucket membership derives from the catalog; checks kept only for order, weights and draws |
| F2 | P2 | Unconditional slow tests `not run` although `v3-lab` `readings.rs` and `ladder/track.rs` match on `Family` | Adopted (verification-rule correction, no new mechanism): lab consumers named in scope; slow tests `run` when lab files change |
| I1 | Intent | Commit attribution: `abebb1754` and `cdf277859` did not each edit every list | Fixed: note cites `abebb1754`/`f0c0ed251` and `cdf277859`/`9b6d452e6`/`c4a471e2e` |
| I2 | Intent | T30 placement, F20/G30 ids, priority position, done details and verification are planner proposals | Recorded as such in the export; the note quotes only the user's chosen option as a user decision |
| I3 | Intent | T28.F01's blocked spec still enumerates per-list extensions in an invariant | Left for F01's resume, when the spec owner re-aligns commit 3 to the landed vocabulary and runs round 3 |
