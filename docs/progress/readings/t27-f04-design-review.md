# T27.F04 design review

Codex plan-design-review of adding T27.F04 (own signal sense) to T27,
reopening the track and its master row, and placing T27.F04 after T28.F03
in the master priority order (2026-11-03). Not a feature reading.

- **Job.** One fresh read-only `codex exec` job (`gpt-6.1-sol`, effort
  `high`) through `scripts/codex-review track-design`, all six checks,
  coverage and Intent, over `docs/roadmaps/t27-social-signals-and-exchange.md`
  and `docs/roadmap.md`, with an intent export of the session that asked for it.
- **Source.** User, 2026-11-03, after being told F02 gives a creature no
  sense of its own signals: "This seems like something we should add a
  feature for. A creature should be able to sense its own signals."

## Coverage

| Check | Verdict | What was examined | Findings or why clear |
| --- | --- | --- | --- |
| C1 Code decomposition | clear | `contracts/input_key.rs`, `contracts/inputs.rs`, `sensors/static_inputs.rs`, `runtime/inputs.rs`, input-use catalog | Existing owners extend without a second signal store or resolver |
| C2 Task decomposition | clear | F04's dependency, verification proposal, master priority | F02 supplies the held state; F04 is independently deliverable; placement is a scheduling proposal |
| C3 Domain boundaries | clear | `docs/architecture.md` §§2–5 | Signals already reach sensors through `BodyView`; no architecture edit; no unpaid debt |
| C4 Premises | finding | intent export, F02 non-goals, design note §3 B, founder inputs, sampler, memory config | F1 |
| C5 Larger design flaw | clear | `abebb17544`, `8e044b77e`, `42d26d43e`, `038441a5d` | Input vocabulary already consolidated; no step-back |
| C6 Workarounds | clear | memory-copy rationale, `BodyView` route, static snapshot, sampler/universe derivation | F04 removes the memory-copy substitute; no adapter needed |

## Findings and dispositions

| ID | Severity | Finding | Disposition |
| --- | --- | --- | --- |
| F1 | P2 (premise) | "memory decays" overstates behavior: `SharedMemoryConfig` decay defaults to 0 | Fixed: note says a memory copy needs a second sink and decays only when configured |
| I1 | Intent | Shape, T27 placement, priority after T28.F03 and verification are planner proposals | Note labels them proposals; confirmed with the user before commit |
