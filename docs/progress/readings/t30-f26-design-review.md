# T30.F26 design review

Track-design review of the T30.F26 row, its T30 Notes entry and its place in
`docs/roadmap.md`'s priority order, added on 2026-11-05 at T30.F24's closure
to pay that feature's accepts A11 and A12
([readings](t30-f24.md)). Report:
`session scratchpad t30-f26-track-design.md`
(`scripts/codex-review track-design`, docs `docs/roadmaps/t30-core-boundaries.md`
and `docs/roadmap.md`, intent export
`session scratchpad t30-f26-intent-export.md`).

## Coverage

| Check | Verdict | What was examined | Findings or why clear |
| --- | --- | --- | --- |
| C1 Code decomposition | finding | `generate_pattern`, the shared point tail, the six generators, `PatternBounds` | F1 |
| C2 Task decomposition | clear | The F24 dependency; the two fixes landing together | Both preserve seeded-world behavior, independent of F25 and the mechanisms |
| C3 Domain boundaries | clear | Pattern, config, world-edit, removal and server routes against `docs/architecture.md` §§1–5 | Ownership and dependency direction intact; no architecture edit |
| C4 Premises | finding | Preservation claims, caller clipping, ordered removal, decision provenance | F2 |
| C5 Larger design flaw | clear | `d96cce7df`, `1fa37ae7b`, `4124eb67c`, `767156182`, `ea78bf70a` | F26 consolidates the remaining bounds and order responsibilities; no redesign needed |
| C6 Workarounds | finding | A11, A12, the fBm clip, noise's pre-shuffle sort, paint dedup | F3; noise's pre-shuffle sort is necessary sampling, not debt |

## Intent

| Source and short quote | Owning requirement | Reconciliation |
| --- | --- | --- |
| Turn 1, user: "Roadmap feature T30.F24 is complete on main" | F26's dependency on F24 and the payer handoff | The payer row supports F24's closure; F24's row is still unchecked |
| Turn 3, user: "Add one T30 row (Recommended)" | One F26 row for A11 and A12 | Records the user's choice of one row over two and over stopping; title and mechanisms are assistant proposals accepted through that option |
| Accepted option: "a sorted point tail" | Ascending `(y, x)` output | Reaches the route shared tail → `pattern::apply` → `Simulation::apply_paint` → removal; `expand_brush` keeps first-seen order |
| Accepted option: "a u16 clip at generate_pattern's entry" | One entry clip replacing fBm's | Reaches every generator; maze's endpoints also need F1's adjustment |
| Accepted option: "then the markers are re-keyed" | F26's markers | The code markers still name T30.F24; F3 |
| Assistant: "Fixing either changes pattern draws" | Why the fixes leave F24 | Overstated for A11: sorting changes output and removal order, not RNG draws; the F26 note distinguishes them |
| Planner: unchanged seeded terrain and pins, placement after F25, not a root | F26 note, Verification line, master order | Planner proposals; static code supports seeded-terrain preservation (callers clip; barriers are written before food and founders; the preview bitmap is order-free) |
| Goal wording "a running world" | F26 Goal | The server rejects painting while `Running`; the Goal now says "a paused live world" |

## Findings and dispositions

| ID | Finding | Severity | Disposition |
| --- | --- | --- | --- |
| F1 | The entry clip allows an exclusive end of 65,536, so maze's `add_edge_openings` still overflows in `u16` (`65535 + 1 - 1`); the done-means should name the endpoint adjustment | P2 [C1] | Adopted (factual correction, no cost): the note names maze's south and east edges as origin plus extent minus one, keeping cell 65,535 |
| F2 | The track Goal ("changes no simulation behavior") and its checked success criterion ("Every row leaves trajectories, populations and draw streams unchanged") are contradicted by F26, which changes the server pattern apply's removal order and the draws for bounds no caller passes | P2 [C4], premise contradicted | User-decided (2026-11-05, Turn 5: "Qualify the Goal (Recommended)"): the T30 Goal and the preservation criterion carry F26's exception (seeded worlds and benchmark pins keep the guarantee; F26 fixes the pattern-apply order and the `u16`-edge overflow); the criterion stays checked; the quote is in F26's Notes entry |
| F3 | The note says the `WORKAROUND(T30.F26)` markers already sit in `patterns/mod.rs`; both still name T30.F24 | P3 [C6] | Adopted (factual correction): the note says T30.F24's closure re-keys them |

Final plan: the reviewed plan plus F1 and F3's corrections and F2's user-decided qualification; no other requirement changed, so the Intent section stands against it.
