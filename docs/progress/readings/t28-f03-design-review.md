# T28.F03 design review

Codex plan-design-review of adding T28.F03 (barrier change diffs) to T28,
reopening the track and its master row, and placing T28.F03 after T28.F02
in the master priority order (2026-11-03). Not a feature reading.

- **Job.** One fresh read-only `codex exec` job (`gpt-6.1-sol`, effort
  `high`) through `scripts/codex-review track-design`, all six checks,
  coverage and Intent, over `docs/roadmaps/t28-niche-construction.md` and
  `docs/roadmap.md`, with an intent export of the session that asked for it.
- **Source.** User, 2026-11-03: "Are we passing a diff to the frontend of
  what changed, so it doesn't have to redraw the whole map?", then, after
  the assistant traced the full-mask path: "Yes, let's draft that as a
  feature".

## Coverage

| Check | Verdict | What was examined | Findings or why clear |
| --- | --- | --- | --- |
| C1 Code decomposition | finding | protocol, projection, session, store, adapter and renderer; paint hook and fertility-cache callers | F1, F2 |
| C2 Task decomposition | clear | F03, its F02 dependency, master priority insertion, proposed fixtures | One independently deliverable transport and rendering feature |
| C3 Domain boundaries | clear | `docs/architecture.md` §§1–3 | Server owns publication and delivery, frontend presentation; no architecture edit; §5 lists no debt here |
| C4 Premises | clear | intent U1/U2 and A1, F02 publication contract, code, history | Full-mask and cache-rebuild claims hold; P1 cursor correction |
| C5 Larger design flaw | clear | `075f8844f`, `399177248`, `12c37bce8` | Repairable within existing owners; no step-back |
| C6 Workarounds | finding | paint snapshot repair, identity-keyed caches, shared-revision fertility invalidation, F02 audit A1 | F1, F2 |

## Findings and dispositions

| ID | Severity | Finding | Disposition |
| --- | --- | --- | --- |
| F1 | P2 | `flushStroke` always follows a paint with a full snapshot, so the painter still downloads the whole static payload | Adopted (in the user's intent, removes a duplicate repair route): F03 retires it for a subscribed client; paint-hook fixture added |
| F2 | P2 | Fertility layer keys on the shared static revision, so every barrier revision rebuilds the full fertility grid with the overlay on | Adopted (in the user's "redraw the whole map" intent, removes an over-broad invalidation): fertility cache survives barrier-only revisions; renderer fixture covers it |
| P1 | Premise (corrected fact) | F02's session cursor records only full `world_static` deliveries, not barrier revisions | Fixed: note says F03 extends delivery tracking and keeps the cursor for base validity |
| I1 | Intent | T28 placement, reopening, priority position, paint coverage and verification are planner proposals | Note labels them proposals; confirmed with the user before commit |
