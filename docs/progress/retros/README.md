# Process retros

One record per process retro, named `<YYYY-MM-DD>.md`; the method is the
[retro contract](../../retro.md). The first
commit that added this directory is the retro baseline: `make retro-due`
counts closures after it.

A record holds, in this order:

- `Covers: TNN.FNN, TNN.FNN, ...` on one line: every feature the retro read.
  `make retro-due` reads this line; a feature listed here is never counted again.
- An escapes table: `defect | caught by | earliest stage that could have | why it did not`.
- A proposals table, ranked by severity:
  `severity | target | change | evidence | kind`. Severity is `escape`,
  `intervention` (a user intervention, blocker or wasted agent), `friction` or
  `cost`. Target is a file, script, agent, skill, hook or setting; change is
  `add`, `change` or `remove`; evidence names a feature, role and event or
  digest signal, never a local path; kind is `mechanical` (a script, check or
  hook) or `judgment` (a rule, landing in a lens template where it can).
- A follow-through table for the previous record's adopted proposals:
  `proposal | signal | before | after`.
- `Decision:` lines the user adds as they accept or decline proposals.

The digests behind a record stay in the ignored `.bench-artifacts/retro/`.
