# T33 design review

Codex plan-design-review of adding T33 (simulation throughput) as a new
track with its first row T33.F01, its master roadmap row and priority-order
entry, and the cited
[food growth performance note](../../strategy/food-growth-performance-research-2026-11-03.md)
(2026-11-03, user direction after the note). Not a feature reading.

- **Job.** One fresh read-only `codex exec` job (`gpt-6.1-sol`, effort
  `high`) through `scripts/codex-review track-design`, all six checks,
  coverage and Intent, over `docs/roadmaps/t33-simulation-throughput.md`
  (new, untracked at review time), `docs/roadmap.md` and the note (new), with
  an intent export of the session that set the requirements (user and
  assistant turns, the wrap-up question and the chosen answer, without tool
  output). `docs/roadmap.md` also carried the user's uncommitted T27.F04 row
  and priority change at review time; those were reviewed in
  [t27-f04-design-review.md](t27-f04-design-review.md) and are not
  dispositioned here.
- **Source.** User, 2026-11-03: "most of the compute cost per tick seems to
  be dedicated to food growth"; "I want to start an independent
  research/brainstorming session"; then, to the question whether R1 should
  become a roadmap feature, "Make R1 a feature".

## Coverage

| Check | Verdict | What was examined | Findings or why clear |
| --- | --- | --- | --- |
| C1 Code decomposition | clear | F01's proposed changes to `ecology.rs`, `state.rs`, `stream.rs`, `FoodResource` and the `World` barrier setters | Sampling, food state and world edits keep their owners; no extra responsibility needs a separate feature |
| C2 Task decomposition | clear | The F01 row, success criteria, priority insertion, the note's R1–R5 | F01 delivers and measures on its own; R2–R5 stay proposals, not prerequisites |
| C3 Domain boundaries | finding | The note's field/mechanism/execution roles against `docs/architecture.md` and `grow`'s sequencing | F3; F01 itself changes no documented boundary, and no listed debt lacks a payer |
| C4 Premises | finding | Eligibility, recovery ordering, trajectory forecasts, sampling and verification claims traced through the intent export, code, T24 records and summaries | F1, F2, F4 |
| C5 Larger design flaw | clear | T24's claim/gather rewrite, the zero-fertility skip (`44022de04`, recorded as `38ba9906`), T28's barrier edits | R1 addresses the remaining rejected sampling work; no step-back |
| C6 Workarounds | clear | The zero-fertility fast path, `NO_PICK`, retained scratch buffers, the proposed eligibility cache | No unmarked workaround needs a prerequisite |

No `step-back:` finding.

## Findings and dispositions

| ID | Severity | Finding | Disposition |
| --- | --- | --- | --- |
| F1 | P2 (C4) | The track defined eligibility as `map_fertility(raw, min, max) > 0`; `CellTerms::habitat_fertility` returns 1.0 when fertility is disabled, so the written formula on a disabled configuration would empty the set and silence recovery | Adopted: eligibility is the resolved habitat-fertility rule recovery applies today (every passable cell while fertility is disabled or the type has no map), the fertility toggle joins the rebuild triggers, and the second success criterion states both |
| F2 | P2 (C4) | The note's R2 replaced `write_back`'s occupied and total counts with gather-row partials and called it bit-identical; recovery writes `next_density` after the gather, so the partials miss its additions and adding deltas does not reproduce the row-ordered `f32` sum | Adopted: R2 folds the counts only on a type that does not recover that tick; a recovering type keeps a final-state reduction over the swapped buffer (the copy still goes); the Summary table, §2 and §4 say so |
| F3 | P2 (C3) | The note's §6 had every mechanism read the previous tick's value of every field, which would put a tick of lag into growth's reads of depletion and grazing (today updated first) and contradict the rule-equivalence claim | Adopted: §6 keeps today's intra-tick order and reads; previous-tick reads are declared per pair only for a future interaction with no current rule, as a decision of the feature that adds it |
| F4 | P2 (C4) | "The three goal worlds do not reach" their floors rested on one 500-tick census and checkpoint totals, not on every recovery decision over 2,000 ticks | Adopted: the fifth success criterion and the verification note make unchanged trajectories a forecast until a parent-build reading over each complete profile (goal worlds and gate) shows whether any type crossed its floor; crossings are predeclared and re-pinned |
| I1 | intent note | `reproducibility.rs` already seeds an initially empty third type and asserts recovery spawned food, so below-floor coverage exists; only a sparse eligible set is new | Adopted in the fourth success criterion and the verification note |
| I2 | unverified | The changed `docs/roadmap.md` also carried the T27 rollup and the T27.F04 priority entry, whose source conversation the export lacked | Out of scope here: those are the user's uncommitted edits, reviewed in [t27-f04-design-review.md](t27-f04-design-review.md) |

Assumptions the reviewer classed as holding: R1 is the selected scope; binomial thinning preserves the hit distribution over the eligible set; fertility, catalog and barrier changes reach `seed_fertility`, `apply_config_transition` and the `World` barrier setters; no debt-payer dependency is needed. Classed unknown and left to the spec: the 0.7× bound and the in-tree sampler's size.

## Intent

| Source quote | Reconciliation |
| --- | --- |
| User: "independent research/brainstorming session that is not constrained by previous findings" | The note's Method and §4 re-rank the earlier tiling lead as an assistant proposal |
| User: "reducing time spent on food growth" | T33.F01 targets the sequential recovery loop in `grow`; the substrate-world criterion measures the phase; the live timings are unverified observations |
| User (quoted in the handoff): "adding complexity/dynamics to various food/barrier/fertility layers"; "many more food types"; "different types of barriers … interact" | Note §6 and R4/R5, candidates only; the earlier conversation was not exported, so the quotations' provenance is unverified |
| User: "Make R1 a feature" | T33.F01: one binomial count then uniform picks in the eligible set with repeats, a declared stream change, conditional on the F1 eligibility rule |
| Assistant proposals: new track, no dependencies, position after T28.F03, 0.7× target, verification selection | Kept apart from user decisions in the export and the rows |

## Could not verify (reviewer)

The handoff's quoted earlier conversation; the T27.F04 source conversation; the live server configuration, Tempo traces, phase counters and the deleted census harness; complete-profile absence of recovery in the goal worlds (now F4); the external attributions; the 0.7× bound and sampler cost. No files were edited and nothing was built or run by the reviewer.
