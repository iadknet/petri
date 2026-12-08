# T33.F02 / T33.F03 design review

Codex plan-design-review of adding T33.F02 (flat sink weight table) and
T33.F03 (sparse sink storage behind the whole catalog) to T33, their two
success criteria, the master priority insertion after T33.F01, and the
cited [creature memory note](../../strategy/creature-memory-research-2026-11-04.md)
(2026-11-04, user direction after the note and an independent Codex read).
Not a feature reading.

- **Job.** One fresh read-only `codex exec` job (`gpt-6.1-sol`, effort
  `high`) through `scripts/codex-review track-design`, all six checks,
  coverage and Intent, over `docs/roadmaps/t33-simulation-throughput.md`,
  `docs/roadmap.md` and the note (new, untracked at review time), with an
  intent export of the session that set the requirements (user and
  assistant turns from the "outside timed phases" question through "Draft
  it now", the wrap-up questions and chosen answers, without tool output).
- **Source.** User, 2026-11-04: "it seems like there is some sort of
  memory leak. Memory usage is up to 14GB. Is this the same problem, or
  another problem?"; then "The genome size and population size are what I
  would consider normal... Is there some way we can store things more
  efficiently and/or use memory more efficiently without compromising
  functionality and performance?"; then "Ask codex to do an independent
  analysis of this problem and see if it comes to the same conclusion";
  then "Draft it now".

## Coverage

| Check | Verdict | What was examined | Findings or why clear |
| --- | --- | --- | --- |
| C1 Code decomposition | finding | F02's runtime table and effects pass; F03's `OutputSinks`, lookup, iteration, serde and edit operations | F1 |
| C2 Task decomposition | clear | The two rows, the F03 dependency, priority insertion, verification proposal | F02 removes runtime descriptors on its own; F03 follows and removes dense genome records |
| C3 Domain boundaries | clear | Proposed owners against `docs/architecture.md`; runtime, mutation, census and server readers | Storage stays genome-owned, execution runtime-owned, transport reads resolved views; no architecture edit; no unpaid debt |
| C4 Premises | finding | Catalog completeness, weight order, mutation sampling, identity hashes, tracing, learner initialization and savings claims through code, history and the export | F1, F2 |
| C5 Larger design flaw | clear | `8c8aee7e1`, `da14af812`, `925a5441f`, `4591d0776`, `8f9c115c9`, `03c13578b` | The rows address the retained representation while keeping the reason for a complete logical catalog; no step-back |
| C6 Workarounds | finding | Dense sink records, runtime descriptor rows, the proposed empty sentinel, catalog projections, trace traversal | F1; the two dense representations are paid by the rows |

No `step-back:` finding.

## Findings and dispositions

| ID | Severity | Finding | Disposition |
| --- | --- | --- | --- |
| F1 | P1 | One shared empty sink cannot stand for every unwired kind: `OutputSink` carries its `kind`, which the server's brain view, the serializer and `Debug` read, so the inspector, wire or debug output would change | Fixed: F03 resolves an unwired kind to that kind's record in one shared catalog of 136 empty records; note §3 says the same |
| F2 | P2 | The 0.6× resident-memory criterion extrapolated one mature live population's malloc heap to three small goal populations whose resident memory also holds grids and runtime infrastructure | Fixed: the criterion is stated per Graph node (about 6.5 KB after F03, 2.2 KB after F02), process RSS is reported beside it, and any ratio is set from the parent reading on those populations; the "conservative against 51%" sentence is replaced |
| A1 | Assumption (unknown) | "Not a leak" is categorical; proportional growth does not exclude a smaller growth-correlated leak | Qualified: note and rows say "no sign of a leak" and name the residual |
| A2 | Assumption (unknown) | The 54% share and the independent Codex report rest on evidence outside the repository | Kept as the note's estimate; the raw histogram, payloads and report stay outside the repository under the telemetry commit rule, noted in the note's §5 |
| I1 | Intent | The split into two rows, their order, the F03 dependency, the placement after T33.F01, the criterion's measurement and the verification plan are planner proposals | Labelled as proposals in the track notes and the master; not confirmed by the user at the time of either review round (round 2, F2), and put to the user with the commit request |
| I2 | Intent | The snapshot-cadence observation in the export is a diagnostic remark, not a requirement | No row; left as an observation |

## Intent

| Source quote | Owning requirement |
| --- | --- |
| "Is this the same problem, or another problem?" | Note §§1–2: the memory is the retained representation; a different problem from the census cost |
| "normal... significantly larger in future simulations" | F02 and F03 reduce per-Graph-node overhead for every creature, with no population or genome cap |
| "without compromising functionality and performance" | F02 keeps weight bits and order; F03 keeps total lookup, catalog iteration, the mutation domain, the wire, `Debug` and traces; the first success criterion names each |
| "Ask codex to do an independent analysis" | Note §4 records the independent read and the constraints it added |
| "Draft it now" | The rows; everything beyond the user's words is marked as a proposal |

## Round 2

After round 1's fixes the user said "It needs a codex review" (2026-11-04).
A second fresh job of the same kind reviewed the final track, master, note
and this readings file, with the export extended by the turns since round 1.
Coverage: C1, C2, C3, C5 and C6 clear; C4 finding (F1, F2 below). No
`step-back:` finding. It judged the round-1 sentinel fix adequate and the
material code claims (full-catalog validation, weight construction,
mutation sampling, `Debug` hashing, per-slot tracing, seeded learners in
unreachable graphs) supported.

| ID | Severity | Finding | Disposition |
| --- | --- | --- | --- |
| F1 | P2 | The second criterion took 6.5 KB per Graph node as the saving, but wired records and the index table remain; a fully wired node saves only F02's share | Fixed: the criterion is computed from the parent's wired-sink census as `136 − w` descriptors (F02) and `136 − w` records less the index table (F03); the savings note says the same |
| F2 | P2 | Round 1's I1 disposition claimed the proposals were "confirmed with the user before commit", which no user turn supports | Fixed: the disposition now records that the user has not confirmed them and that the commit request puts them to the user |
| W1 | Workaround table | The `read_only_list!` slice façade over `OutputSinks` cannot survive sparse storage and should become logical reads, not a retained dense shadow | Adopted into the F03 note |

Could not verify (both rounds): the raw histogram, creature payloads,
type-size output, telemetry series and the independent Codex report, which
stay outside the repository; F01's originating conversation, outside this
export; realized savings and unchanged trajectories, which are the rows'
verification obligations.
