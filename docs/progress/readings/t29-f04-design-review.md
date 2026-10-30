# T29.F04 design review

Codex plan-design-review of adding T29.F04 (body mutation rate) to the T29
track, reopening it, its master priority-order entry and the cited
[heredity architecture note](../../strategy/heredity-architecture-2026-10-22.md)
(2026-10-29). Not a feature reading.

- **Job.** One fresh read-only `codex exec` job (`gpt-6.1-sol`, effort
  `high`) through `scripts/codex-review track-design`, all six checks,
  coverage and Intent, over `docs/roadmaps/t29-heredity.md`,
  `docs/roadmap.md` and the note, base `45e6c3b4f`, with an intent export of
  the session that set the requirements (user turns verbatim, assistant
  claims and proposals, without tool output).
- **Process miss.** The rows were committed at `3d60ba23d` before this
  review ran; the review and these dispositions follow in the next commit.
  The user flagged it ("You keep forgetting to do the required roadmap
  changes reviews."); the same commit moves the review into its own
  `docs/workflow.md` section and names it in `CONTRIBUTING.md` and `AGENTS.md`.
- **Source.** User, 2026-10-29: "It looks like our recent refactors broke
  phenotype evolution (colors are staying the same).", then "I feel like we
  need a separate body gene mutation rate or something?" and "Yes, let's
  create a row for body rate setting".

## Coverage

| Check | Verdict | What was examined | Findings or why clear |
| --- | --- | --- | --- |
| C1 Code decomposition | clear | `MutationConfig`, `MutationEngine`, `mutation::body`, `BodyGenome`, `Zygote`, body censuses | Config, sampling, edits, birth assembly and observation keep separate owners |
| C2 Task decomposition | finding | F04's dependencies, sweep, criterion and verification; T30.F17/F19, T27.F02 | F1 |
| C3 Domain boundaries | clear | `docs/architecture.md` §§1–5 | A second chromosome rate changes mutation policy, not ownership or dependency direction; G28 → T30.F17, G29 → T30.F19 |
| C4 Premises | finding | Intent export, note, config bounds, supply code, F02 readings | F2, F3 |
| C5 Larger design flaw | clear | `cb4c3d94f`, `d161a99a9`, `52fe27e78`, `e4db367c3`, `80caf8979`, `7c0ad3143` | Existing chromosome and owner seams take F04; no step-back |
| C6 Workarounds | clear | Engine snapshots, public genome nodes, copied frontend defaults | F04 waits on their payers (T30.F11 → F17, T30.F19) rather than extending them |

## Findings and dispositions

| ID | Finding | Disposition |
| --- | --- | --- |
| F1 (P2, C2) | The criterion counts distinct six-channel arrays (`BodyCensus`), before the RGB mapping display and perception use; F02 already reported 3–4 arrays while colours looked the same | Upheld. The criterion and notes now require the rendered RGB spread against the T29.F03 goal reading |
| F2 (P2, C4) | The notes recorded the assistant's capacity log width as about 1.4; `body_ranges` spans `[capacity.min, lifecycle.max_energy]`, 50 to 800 by default, about 2.77 | Upheld, verified in `creature/body.rs` and `DEFAULT_MAX_ENERGY = 800.0`. Notes corrected: a matching step is about ±1.06 (up to ×2.9 per event), coarse but not a near-random reassignment. The figure was part of the case the user accepted, so it went to the user, who kept the separate rate and confirmed F04 changes no step size |
| F3 (P2, C4) | The cited note still states one shared rate and a total of `Binomial(genome_size, rate)` | Upheld. The note's "Mutation supply" section marks the body rate superseded by F04, states the two-chromosome sum and leaves the founder anchor to F04's spec |

The review also flagged the notes' "today's capacity and share frequency"
for 0.1: it is the frequency before T29.F02. Corrected, and 0.1 is labelled
a candidate, not a measured value.

## Intent

| Source and short quote | Owning requirement | Reconciliation |
| --- | --- | --- |
| User turn 1: "colors are staying the same" | F04 goal and criterion | Rate and step reach `sample_body_edit` → `BodyGenome::apply` → channels → RGB; verification now reads RGB (F1) |
| User turn 2: "would this adjust the capacity evolution too?" | F04 covers capacity and both shares | All three scalars use the body supply loop; the range argument was wrong (F2) |
| User turns 2–3: "separate body gene mutation rate"; "create a row for body rate setting" | F04's own config rate | Directly supported; conception passes `config.mutation` to the engine, no route bypasses the body loop |
| Assistant turn 2: one rate per chromosome, sweep near 0.1, raise `channel_step` | F04 scope | Proposals before the user's assent; the default stays a measured choice. The `channel_step` retune was dropped after the review (user: "Yes, drop the color retune"): F04 changes no step size |
| Assistant turn 2: masks about 18× faster, founder anchor to re-decide | Mask readings, open anchor decision | Arithmetic and the 87-unit anchor hold; inheritance filters need no change |
| Assistant turns 2–3: not heritable, placement, dependencies, order, verification | F04 notes, master order | Labelled assistant proposals; dependencies follow the standing debt-first rule |

Could not verify, per the review: the effect of the proposed default on
rendered colour and ecology (unmeasured until F04 runs), and the
assistant's biological claims on mutation hotspots and rate modifiers.
