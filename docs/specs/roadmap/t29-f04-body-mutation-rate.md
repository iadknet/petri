# T29.F04 — Body Mutation Rate

**Status**: Complete
**Last updated**: 2026-11-02
**Feature**: T29.F04
**Track**: [T29 — Heredity](../../roadmaps/t29-heredity.md)

## Goal

Loci differ in mutation rate (the row's natural analog): the body chromosome
draws its events at its own per-unit rate, `mutation.body_per_unit_rate`, one
setting for all seven body genes, while the brain keeps `per_unit_rate`.
Supply stays one Bernoulli trial per unit per chromosome:
`Binomial(brain units, per_unit_rate)` then
`Binomial(BodyGenome::UNITS, body_per_unit_rate)`. The brain rate keeps its
value, so brain supply is unchanged. The body default is the pick of a
predeclared sweep on the three goal worlds, under which capacity, both
shares, colour and kin tag move from their founder values within a goal run.
Every step size is unchanged. The goal readings add the rendered RGB spread
of colour, read against the T29.F03 configuration.

## Non-Goals

- Changing any step size (`phenotype.*`, `capacity.log_step`, `share.log_step`, the kin and mask bit flips) (user, 2026-10-29).
- A heritable rate or rate-modifier gene; a rate per body gene.
- Changing `per_unit_rate`'s value or name, the founder, its 87 units, or the replication and gestation anchors.
- Body readings as metric gauges, on creature windows or in the inspector; the bench readings carry them.
- A long-run reading: deferred to the next goal-long carrier (Notes).

## Inputs and Invariants

| Input | Where | What F04 takes from it |
| --- | --- | --- |
| Track row, criterion 4, Notes | `docs/roadmaps/t29-heredity.md` (F04 row; fourth criterion; "F04 (user, 2026-10-29)"; "F02 predeclares its re-pins") | One config rate for every body gene beside `per_unit_rate`, supply `Binomial(units, rate)` per chromosome, default chosen by a goal-world sweep (0.1 a candidate, not a measured value), RGB spread rather than only distinct arrays, no step change, not heritable, the anchor decision left to this spec, mask readings, viability first, gate + goal |
| Design note | `docs/strategy/heredity-architecture-2026-10-22.md` ("Mutation supply: one law", "Consequences to accept") | Per-chromosome draws; F04 supersedes the shared body rate; body variation at the shared rate is about 0.0056 events per gene per birth |
| Track-design review | [`t29-f04-design-review.md`](../../progress/readings/t29-f04-design-review.md) | Rendered RGB, not channel arrays (F1); capacity spans `[capacity.min, lifecycle.max_energy]` (F2) |
| T29.F03 | invariants 3, 5, 6, 8; its goal summary, the goal epoch | Seven body genes drawn uniformly, `Body.*` operators, the 87-unit founder and `0.485 / 87`, the body census and bench `body` block, the re-pin list and the GNU/Linux x86_64 viability method |
| T30.F17, T30.F19 | their Goals | Genome owner operations unchanged; the panel reads every default and founder count from the server's defaults projection, so a new config field needs no copied default |
| Audit | [readings](../../progress/readings/t29-f04.md), rows B1–B2 | Both in-feature |
| Code | `config/simulation.rs:932-1005,1205-1210,1585-1592`, `mutation/engine/mod.rs:43-52,172-216`, `neighborhood/{body_census.rs,drift.rs:145-157}`, `creature/colour.rs:68`, `v3-cli/src/bench/body.rs`, `v3-telemetry/src/trace.rs:412`, `v3-lab/src/{run.rs:439,campaign.rs:935}`, frontend `MutationSection.tsx`, `runtime/groups.ts:227` | What changes |

Research: mutation rates differ among loci and among classes of locus,
and models treat the rate as a per-locus parameter (Baer, Miyamoto and
Denver, "Mutation rate variation in multicellular eukaryotes", *Nat. Rev.
Genet.* 8, 2007; Lynch, "Evolution of the mutation rate", *Trends Genet.* 26,
2010). Evolutionary-computation practice gives each class of variation its own
probability (NEAT's separate weight, node and link rates: Stanley and
Miikkulainen, *Evol. Comput.* 10(2), 2002). Options: a second rate on the
existing per-unit law (the row); larger body steps (rejected by the user);
a heritable rate gene (rejected in the row). Extending the existing engine
needs no library.

Anchor decision: `per_unit_rate` stays `0.485 / 87`, now the brain's rate.
Re-anchoring it to `0.485 / 80` (brain-only 0.485) would add a second cause
(8.75 % more brain events) to a feature whose question is the body; keeping
it leaves the founder's brain supply at the epoch's `80 × 0.485 / 87 ≈ 0.446`
events per birth.

| # | Invariant |
| --- | --- |
| 1 | **Config.** `MutationConfig` gains `body_per_unit_rate: f64`, documented as the chance that one body gene requests one body event at birth; `per_unit_rate`'s doc says it governs brain units. A missing field takes `default_body_per_unit_rate()`; `normalize` clamps a finite value to `[0, 1]` and replaces a non-finite one by the default, as for `per_unit_rate`. The field reaches the server's defaults projection, the generated `MutationConfig.ts` and `run.started` with no other edit. The config schema gains an optional field, so `PROTOCOL_VERSION` stays `v3alpha19`. |
| 2 | **Supply.** `requested_event_count` takes the rate it draws at; `apply_mutations_on_units` draws `units.brain` trials at `per_unit_rate`, then `units.body` trials at `body_per_unit_rate`. Draw order, brain dispatch, the uniform gene pick and each gene's draws are unchanged (T29.F03 invariant 3). Callers keep reaching supply only through `apply_mutations_in` / `apply_mutations_on_units`; the one-event screens pass units `(1, 0)` and are unaffected. |
| 3 | **Equal rates are today.** With `body_per_unit_rate == per_unit_rate` every draw stream and trajectory equals main's: a test pins the draw-stream hash (`mutation/engine/draw_stream_tests.rs`) under that config at main's value. |
| 4 | **Mutation off is one owner operation (B1).** `MutationConfig::disable_supply(&mut self)` sets every chromosome's rate to 0, added before the second rate. Every site that means "no mutation" calls it in place of writing `per_unit_rate = 0.0` (`tests/common/mod.rs:34`, the no-mutation fixtures, `v3-lab/src/campaign.rs:1398`). The lab's built-in `mutation-off` arm is the reference arm's config with `disable_supply` applied, and its recorded overlay `content` is the resolved `mutation` rates serialized from that config, not a hand-written key list. A site that forces events, or zeroes only the brain, states the rates its assertion needs. The lab `Fidelity` record reports both rates; its body rate is optional (`#[serde(default)]`), absent in a summary written before T29.F04, which `report` still renders back to `SUMMARY_VERSION_MIN`, and omitted from the report line when absent; historical fixtures stay as committed. |
| 5 | **Founder anchors.** The config test pins `per_unit_rate × brain_units()` of the founder to `80 × 0.485 / 87` and `body_per_unit_rate × BodyGenome::UNITS` to `7 ×` the default; `default_config_matches_spec` pins both defaults. `FOUNDER_GENOME_SIZE_UNITS` stays 87. |
| 6 | **Rendered colour.** `BodyCensus` adds `rgb_spread`, the root-mean-square Euclidean distance of the living creatures' rendered colours from their mean, and `rgb_distance_from_founder`, the mean Euclidean distance from the founder's rendered colour, both in RGB units (0–255 per channel) through `creature::colour::channels_to_rgb`, the mapping perception and the server use. The bench `body` block formats both (`null` at extinction, as the block is). `distinct_colours` and `founder_colour_fraction` stay as they are. |
| 7 | **Sweep and pick.** The sweep below chooses the default; `default_body_per_unit_rate()` returns the pick, and its doc names the sweep and the readings file. |
| 8 | **Supply rule stated once (B2).** The runtime-config reference spec's `mutation` rows state both rates, their defaults and the per-chromosome law; the mutation, reproduction, creature-identity and protocol reference specs state the law without numbers and link it; the protocol examples carry the current values; the drift report's `supply_rule` string names both rates; the panel's mutation fields gain a `mutation.body_per_unit_rate` row beside `per_unit_rate`, bounds `[0, 1]`, in the same group (`runtime/groups.ts`); the `per_unit_rate` row is labelled "Rate per Brain Unit" and its tooltip names brain units, the new row's names body units, both from the projection's `founder`; the reference sentences that count the body chromosome's genes say seven (`v3-creature-identity-spec.md`, `v3-phenotype-spec.md`, `v3-runtime-config-spec.md`). |
| 9 | **Re-pins**, one cause, the body default: every draw stream that reaches a body event (draw-stream hash, `body_supply_tests`), `tests/applied_trajectory.rs`, `tests/baseline_worlds.rs`, `tests/viability.rs` (default and GNU/Linux x86_64 pins, the latter by T29.F02's method), census pins (bench and server), `bench_artifacts` digests and rate literals, config digests, the drift `supply_rule` text, lab fixtures, frontend fixtures, reference specs, and the gate and goal epochs. A re-chosen fixture seed keeps its precondition and assertions. |

**Sweep.** Arms: `body_per_unit_rate` ∈ {`0.485 / 87` (control: the T29.F03
configuration by invariant 3), 0.05, 0.1, 0.2, 0.4}, each on the three goal
worlds (seeds 11, 22, 33) at 2,000 ticks, 10,000 founders on 1,600², through
`PROFILE=sweep --config` with scratch copies of the checked-in goal recipes
that add only `mutation.body_per_unit_rate` (the T26.F02 method), under
`.bench-artifacts/t29-f04/sweep/`, never committed. It runs on the code of
invariants 1–6 before the default changes. Each arm-world is read at its
tick-2,000 sample:

| Test | Passes when |
| --- | --- |
| Persistence | the world's final population is above 0 |
| Capacity, steal share, give share | each median differs from the founder body's value (`creature::founder`) |
| Colour | `founder_colour_fraction` < 0.5, and `rgb_spread` and `rgb_distance_from_founder` above the control arm's in the same world |
| Kin tag | `kin_hamming_within_clade` ≥ 1.0 (`null` fails) |

The pick is the smallest arm that passes every test in all three worlds. If
none does, no default is set and the spec owner reports it to the user. The
readings file records each arm's recipe override, command, exit status,
summary hash and the table's values beside `rgb_spread` and
`rgb_distance_from_founder`; the control arm's final populations are expected
to equal the T29.F03 goal summary's (5,091, 356, 3,983), and a difference is
reported.

## Architecture

Owners touched ([`docs/architecture.md`](../../architecture.md) section 3):
`config` (the schema gains one field and its normalization, and owns
`disable_supply`, the one way to switch every chromosome's supply off), `mutation`
(supply, which owns the rule this feature changes: `requested_event_count` and
`apply_mutations_on_units` in `mutation/engine/mod.rs`; the body policy
`mutation/body.rs` is unchanged), readers (`neighborhood/body_census.rs`
computes the RGB readings once, through `creature::colour`, the one
rendering owner), and outer crates that only format, export or show:
`v3-cli/src/bench/body.rs`, the actions phase group in
`v3-telemetry/src/trace.rs`, the server's existing defaults projection (no
server code change), the frontend field and the lab's overlay. Paths that
interpret the supply rule: the drift walk (`neighborhood/drift.rs:140-157`,
founder units through the engine), the one-event screens
(`neighborhood/mutation_effects/mod.rs:443`, `input_use/mod.rs:533`, units
`(1, 0)`), the lab `Fidelity` record and the panel tooltips; all reuse the
engine or read the config, and none keeps a separate policy. No boundary
changes, no section 5 debt exists to pay or use, and `docs/architecture.md`
is unchanged.

## Telemetry

| Signal | Kind | Source | Context carried |
| --- | --- | --- | --- |
| `mutation.body_per_unit_rate` in `run.started` | log record body | the effective config | none beyond the record's own (F06 records table) |
| `petri.config.mutation.body_per_unit_rate` | span attribute on the `actions` phase span and the `creature_window` root | the effective config, beside `petri.config.mutation.per_unit_rate` (`trace.rs:412`, expected list in `trace/tests.rs`) | the span's standard attributes |

No metric is added: body events by gene are already in
`mutation_operator_funnel_total_by_operator` (`Body.*` keys), and the RGB
readings are bench census values.

## Verification Plan

**Question.** Does a separate body rate, set by the sweep's pick, move
capacity, both shares, colour and kin tag off their founder values in every
goal world without extinction, while the founder's brain supply stays
`80 × 0.485 / 87`? A goal world where one of those genes fails the sweep's
test at tick 2,000 under the new default, an extinction, or any other brain
supply shows it wrong.

| Check | Declared | Reason |
| --- | --- | --- |
| Benchmark profiles | `gate + goal` | a production default changes trajectories and births' draw cost, which gate reads; goal reads the 2,000-tick body readings the criterion names (the sweep is an implementation task). |
| Slow tests (`make rust-test-slow`) | `run` | the lab's mutation-off overlay and `Fidelity` change (`crates/v3-lab`). |

## Implementation Tasks

- [x] B1, B2 and invariants 1–6 and 8 with the default equal to `per_unit_rate`'s value; the invariant-3 test passes and no trajectory pin moves (only config digests and schema-derived fixtures).
- [x] Task 1 follow-ups (requirement answers, 2026-11-01): the optional `Fidelity` body rate with `summary-v2-wall.json` restored to its committed bytes (invariant 4); the seven-gene reference sentences (invariant 8).
- [x] Sweep (benchmark specialist) and its readings table; record the pick (0.1).
- [x] Set the default to the pick (invariant 7); viability first (`cargo test -p v3-core --test viability`), then the invariant-9 re-pins; the founder-mean supply test (`per_unit_supply_founder_mean_matches_rate_times_genome_size`, `mutation/engine/tests.rs`) expects `80 × per_unit_rate + 7 × body_per_unit_rate`, each chromosome at its own rate.
- [x] Declared profiles and slow tests (benchmark specialist).

## Verification

- [x] Focused tests: config (default, missing, non-finite, clamp, anchors), engine (per-chromosome rates, invariant 3), census and bench `body` block (RGB readings), lab overlay and optional `Fidelity` body rate (v2 fixture as committed), trace attributes, frontend field and tooltips -> all pass at the default 0.1, with the re-pinned literals and fixture seeds of the readings' Task 3 section; `gate_profile_has_no_severe_regression_against_series_references` fails with a `pass_cap_hits` severe against the T29.F03 gate epoch, which awaits the user's accept-or-remediate decision; commands and results in the readings file.
- [x] Sweep: per-arm table and local summary hashes in the readings file.
- [x] For each declared benchmark profile: summary stored at `docs/progress/features/t29-f04-body-mutation-rate.json` (gate) and `t29-f04-body-mutation-rate-goal.json`, local raw hash/byte count and verification time checked, series entry points to the summary, and no new full report staged.
- [x] `make check` and `make rust-test-slow` on the tested commit `3787e89ee`: `make check` exit 0; `make rust-test-slow` exit 0, 6 passed, 0 failed (readings file).

## Performance and Goal Impact

**Predeclaration — written before the run.** Natural analog: loci differ in
mutation rate; it reaches creatures through every birth (how often the body
genes change) and through what those genes do in the world: capacity, the
shares, the colour neighbours see, kin affinity and which memory slots pass.

Compute: a birth still draws seven body Bernoulli trials; body events rise
from about 0.039 to `7 × r` per founder-size birth (`r` the pick), each a few
draws and an O(1) edit; the census adds an O(N) RGB pass at sample
checkpoints. Gate `wall_clock_ms_per_creature_tick` is predeclared within the
25 % flag threshold against the gate epoch
(`t29-f03-heritable-memory-inheritance.json`), ±5 % as a hypothesis.
Trajectories move with one cause (invariant 9): the gate's deterministic
block and the goal series differ from their epochs, and both epochs re-pin in
the closing commit. A `severe` blocks closure until remediation removes it or
the user accepts it.

| Indicator | Expected | Shown wrong by |
| --- | --- | --- |
| Founder supply | brain exactly `80 × 0.485 / 87 ≈ 0.446` events per birth, body `7 × r` (tests) | any other value |
| 2,000-tick persistence, three worlds | every world persists, as in the goal epoch (`t29-f03-heritable-memory-inheritance-goal.json`); population shifts are observations | an extinction |
| Body events by gene | each of the seven genes about a seventh of `Body.*` applied events, about `r / 0.0056` times the epoch's per birth | a body gene with zero applied events in a world |
| Capacity, shares, colour, kin tag at 2,000 ticks | each passes the sweep's test in every world; each world's run equals the pick arm's (same config and seed) | a failed test |
| `rgb_spread`, `rgb_distance_from_founder` | above the sweep's control arm in every world | at or below the control in a world |
| Capacity and share distributions | p10–p90 width at least the epoch's in every world, as a hypothesis; no direction for the medians | — |
| Mask bit frequencies | below the epoch's: about `r / 16` flips per bit per birth against 3.5 × 10⁻⁴; no bar | a missing reading |
| Memory-reading behavior and cognition (`decided_passes`, plasticity, neighborhood and drift readings) | may change through altered draws, faster mask flips and kin-tag decorrelation; no direction | — |

**Measured verdict.** Gate (make exit 2, CLI exit 3, `severe=true`) and goal
(exit 0, `severe=false`) ran once each at `06ea4a229`, recorded at `614fce5a8`.
Gate vs its epoch, per creature-tick: `pass_cap_hits` 0.000605 → 0.002536
(+319 %, severe; seed 33 holds 298 of 364 hits), `decided_passes` 0 → 0.000773
(severe), `vm_steps` +10.3 % (flag), other work counters within about 2.5 %;
wall clock +7 % vs `t31-f01`, inside the predeclared 25 %. Goal: every pooled
counter ok (`pass_cap_hits` −28.6 %, `vm_steps` −31.6 %); every world persists
with a larger final population (Orchards 6,508 vs 5,091, Canyon 1,537 vs 356,
Confluence 6,595 vs 3,983); Orchards clades 70 → 49. Both severes count how
brain passes end, not the cost of a pass, and follow from the one cause of
invariant 9: at the sweep's pick, body and colour changes alter what brains
read from the first births, and the equal-rate build reproduced main's draw
streams and passed the gate. User decision, 2026-11-02, on that account:
"Accept both". Both epochs re-pin to the T29.F04 summaries.

- Summaries: [gate](../../progress/features/t29-f04-body-mutation-rate.json),
  [goal](../../progress/features/t29-f04-body-mutation-rate-goal.json).
- Full readings: [`docs/progress/readings/t29-f04.md`](../../progress/readings/t29-f04.md).

## Success Criteria

- [x] The body chromosome draws at `body_per_unit_rate`, one setting for every body gene, apart from the brain's `per_unit_rate`, whose value and founder brain supply are unchanged; every step size is unchanged.
- [x] The default is the sweep's pick under the predeclared rule, and under it capacity, both shares, colour and kin tag pass the sweep's tests in every goal world at 2,000 ticks.
- [x] The goal readings report body events by gene, capacity and share distributions, distinct colours, `rgb_spread` and `rgb_distance_from_founder` against the control arm, kin-tag diversity and both masks' bit frequencies; the declared profiles and slow tests ran and their readings are recorded.

## Notes for AI Agents

- Decision: one body rate beside `per_unit_rate`, not heritable, every step size unchanged (user, 2026-10-29, track Notes "F04": "I didn't think we were making any changes to the discreet jump size", "Yes, drop the color retune").
- Decision: `per_unit_rate` keeps `0.485 / 87` as the brain's rate; the founder's brain supply stays 0.446 events per birth (the row leaves this to the spec; Inputs, anchor decision).
- Decision: audit rows B1 and B2 are in-feature refactors of this feature ([readings](../../progress/readings/t29-f04.md)).
- Deferred: the body genes' and masks' long-run readings at the new rate go to the next goal-long carrier, T27.F02 (its bench `body` block carries them).
- Decision: final review (2026-11-01) — code-health P3 on the two-step undo_t29_f04 adopted and fixed; design lens clear on every coverage line.
- Decision: final review (2026-11-01) — correctness P1 is the gate pass_cap_hits severe (0.000605 → 0.002536 per creature-tick vs the T29.F03 gate epoch); no code remediation, settled by the user's acceptance below.
- Exception: the gate `pass_cap_hits` and `decided_passes` severes are accepted (user, 2026-11-02, "Accept both"); a trajectory effect of the body default, not per-pass cost (Measured verdict); gate and goal epochs re-pinned to the T29.F04 summaries.
- Cost: `/usage` totals not collected in-session (a user command); implementer passes 5 (four briefs, remediation) with advisor consults 2, 2, 2, 1, 1; spec-owner resumes after the Plan step 3; Codex spec challenge rounds 2, final verdict ready; final review findings: correctness 1 P1 (gate severe, accepted by the user), design 0, code health 1 P3 (fixed); a benchmark dispatch timed out once behind another session's run.
