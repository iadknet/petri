# Process retros

One record per process retro, named `<YYYY-MM-DD>.md`; the method is the
"Process retro" section of [`docs/workflow.md`](../../workflow.md). The first
commit that added this directory is the retro baseline: `make retro-due`
counts closures after it.

A record holds, in this order:

- `Covers: TNN.FNN, TNN.FNN, ...` on one line: every feature the retro read.
  `make retro-due` reads this line; a feature listed here is never counted again.
- A proposals table: `target | change | evidence | expected saving | kind`.
  Target is a file, script, agent, skill, hook or setting; change is `add`,
  `change` or `remove`; evidence names a feature, role and digest metric, never a
  local path; kind is `mechanical` (a script, check or hook) or `judgment` (a rule).
- A follow-through table for the previous record's adopted proposals:
  `proposal | signal | before | after`.
- `Decision:` lines the user adds as they accept or decline proposals.

The digests behind a record stay in the ignored `.bench-artifacts/retro/`.
