# T30.F27 design review

Track-design review of the T30.F27 row, its T30 Notes entry, debt G31 and
the architecture's host sentence, and its place in `docs/roadmap.md`'s
priority order, added on 2026-12-08 after GitHub's Linux CI moved census
pins taken on macOS (pull request 13). Report:
`session scratchpad t30-f27-track-design.md`
(`scripts/codex-review track-design`, docs `docs/roadmaps/t30-core-boundaries.md`,
`docs/roadmap.md` and `docs/architecture.md`, intent export
`session scratchpad t30-f27-intent-export.md`). The architecture sentence
also ran `scripts/codex-review arch-scenarios` on the corrected plan
(`session scratchpad t30-f27-arch-scenarios.md`).

## Coverage

| Check | Verdict | What was examined | Findings or why clear |
| --- | --- | --- | --- |
| C1 Code decomposition | clear | F27's call sites in runtime evaluation, action decoding, body edits, mutation, food growth, fertility, patterns, config and clade readers | Replacing the arithmetic implementation moves no domain rule and creates no second owner |
| C2 Task decomposition | finding | F27's dependency and priority declarations, the master's debt-first requirement, the T31 and T32 roots, the concurrent-start rule | F1 |
| C3 Domain boundaries | clear | The row against `docs/architecture.md` §§2–5 and core's import surface | The desired state is in §4 and G31 names F27 as payer; no debt lacks a payer |
| C4 Premises | finding | Export turns A–D, the debt-first record, platform-scoped reproducibility, the locked RNG, F27's verification | F1, F3 |
| C5 Larger design flaw | clear | `322044823`'s platform pins, `b142de717`'s census ignore, `27d4ecbba`'s logarithmic food sampling, the body-gene mutation history | F27 repairs the shared arithmetic source instead of adding another platform exception |
| C6 Workarounds | finding | The census ignore, `platform_digest`, their introducing commits | F2 |

## Intent

| Source and short quote | Owning requirement | Reconciliation |
| --- | --- | --- |
| Turn B, user: "yes" (to tracking down the platform-dependent operation) | F27's source-level repair | The crafted fixture seeds founders and runs eight production ticks, so core's arithmetic reaches it; the causing call is not identified |
| Turn D, user: "Let's do this for now ... `#[cfg_attr(not(target_os = "macos"), ignore)]`" | The interim ignore | In `b142de717` under `WORKAROUND(T30.F27)`; F27 removes it. It grants no exception to debt-first scheduling |
| Turn D, user: "create the roadmap row" | F27, the reopened T30 rollup, the master priority entry | Supports the row; title, T30 placement, priority, `libm` and the verification profiles are assistant proposals, recorded as such |
| Turn C, assistant: "Route every such call through one pure-Rust implementation" | F27's mechanism, §4's sentence, G31 | The named host calls exist; the implementation is the spec's choice |
| Turn C, assistant: "trajectories shift ... need a predeclared re-pin" | The track exception and F27's verification note | Arithmetic feeds trajectories and fingerprints; the moved set is unmeasured |
| Master record: "all architecture debt is paid first" | F27 as a dependency of the mechanism roots | F1; decided by the user after the review |
| After the review, user: "Yes, make it a dependency (Recommended)" | T31.F03, T31.F06, T32.F01 and T32.F03 depend on T30.F27 | Recorded on the four rows, in F27's Notes entry and in the master's placement note |

## Findings and dispositions

| ID | Finding | Severity | Disposition |
| --- | --- | --- | --- |
| F1 | F27 was declared "not a dependency of the remaining mechanisms", against the master's recorded debt-first requirement; priority position does not stop T31.F03 or T31.F06 starting first | P1 [C2, C4], premise contradicted | User-decided (2026-12-08: "Yes, make it a dependency (Recommended)"): T31.F03, T31.F06, T32.F01 and T32.F03 depend on T30.F27; the contrary sentence is gone |
| F2 | The done-means left `platform_digest` (`crates/v3-core/tests/viability.rs`, `322044823`), which selects separate Linux x86_64 expectations in three trajectory tests; re-pinning both branches would keep the matrix green on different bits | P1 [C6] | Adopted (factual correction): the done-means and G31 name the helper and require one digest per fixture |
| F3 | "Every host" is wider than the change can deliver: `SmallRng` picks its generator by pointer width | P2 [C4] | Adopted (factual correction): the Goal, the criterion, §4 and the Notes entry scope the guarantee to macOS arm64 and Linux x86_64 at the locked dependencies |

The architecture review cleared T30.F27 and G31 and all eight open rows'
dependency chains. Its one finding (P3: §4's tick map keeps the dated
history of the per-purpose stream cut) concerns text this change did not
write; advisory, not taken here.

Could not verify, from the report: the CI logs and the 2026-10-29 failures
behind the export's figures, which call moves today's two pins, and the
full re-pin set (the body-supply fingerprint and the seed-time map digests
may move besides the census and viability families).

Final plan: the reviewed plan plus F2 and F3's corrections and F1's
user-decided dependency; no other requirement changed, so the Intent
section stands against it.
