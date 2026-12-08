# Diverse Ecosystems and Complex Cognition

**Status**: Active
**Last updated**: 2026-12-08

Program 2. Program 1 (2026-09-02 to 2026-10-12) is archived with what it
closed, what made evolution start working and the findings it carried
forward in [`docs/archive/program-1/README.md`](archive/program-1/README.md).

## Success Definition

Petri succeeds when its world feels alive: long-running seeded runs sustain
many coexisting ways of making a living, and lineages keep evolving behavior
that depends on remembering, learning, and predicting rather than reacting
alone. Progress is tracked, not proved. A small set of diversity and cognition
indicators, read on the goal profiles at the close of the features that
declare them, rises across the series of closed features, and each rise is
attributed to the feature whose closure moved it.

## Track Roadmaps

- [x] **T25 — Edge Groups and Per-Edge Learning** — [Roadmap](roadmaps/t25-edge-groups-and-learning.md) — Depends on: None
- [x] **T26 — Body Traits** — [Roadmap](roadmaps/t26-body-traits.md) — Depends on: None
- [x] **T27 — Social Signals and Exchange** — [Roadmap](roadmaps/t27-social-signals-and-exchange.md) — Depends on: T26, T29, T30
- [x] **T28 — Niche Construction** — [Roadmap](roadmaps/t28-niche-construction.md) — Depends on: T26, T27, T29, T30
- [x] **T29 — Heredity** — [Roadmap](roadmaps/t29-heredity.md) — Depends on: T25, T30
- [ ] **T30 — Core Boundaries** — [Roadmap](roadmaps/t30-core-boundaries.md) — Depends on: None
- [ ] **T31 — Reward Learning** — [Roadmap](roadmaps/t31-reward-learning.md) — Depends on: T25, T30
- [ ] **T32 — Brain Composition** — [Roadmap](roadmaps/t32-brain-composition.md) — Depends on: T30
- [ ] **T33 — Simulation Throughput** — [Roadmap](roadmaps/t33-simulation-throughput.md) — Depends on: None

## Final Success Criteria

- [ ] The goal readings' ecological-diversity indicators (surviving lineage count and lineage entropy first, richer strategy measures as they are added) rise across the series of closed features that declare a goal profile, relative to the series' first reading, and each rise survives at least one later reading.
- [ ] The goal readings' cognition indicators (memory sensitivity first, learning and prediction measures as they are added) rise across the series of closed features that declare a goal profile, relative to the series' first reading, and each rise survives at least one later reading.
- [ ] No severe unjustified compute regression is present in the goal series, and the gate profile still finishes inside `make check`.

## Notes for AI Agents

Standing rules. Execution policy stays in [`docs/workflow.md`](workflow.md).

- Every mechanism feature is grounded in a natural analog and reaches
  creatures through the world or the body, never through a sensor or a
  computation invented for the feature. Only geometry may be built in: which
  sensor field corresponds to which direction. The one sensed exception is
  self-referent matching: how closely another creature's carried cue
  matches one's own, as an animal smells kin (user, 2026-10-20; today the
  kin-tag affinity). Ordinary condition readings of another body (its
  energy, its readiness) are facts, not comparisons. Its roadmap goal line names
  the analog first. Measurement features are exempt.
- Every track, row and spec follows [`docs/architecture.md`](architecture.md),
  the desired architecture: one owner per concept, dependencies pointing
  down, composition over inheritance.
- Brain and sensorimotor features improve what evolution can find on its
  own; they never target a specific behavior. Specific sensors and scenes are
  yardsticks only.
- Energy is ecological accounting: every new capacity has an applied cost or
  tradeoff owned by the feature that introduces it, unless the user grants an
  explicit exception recorded in the feature's design note.
- Backward compatibility is never a constraint: no existing world, creature,
  genome, artifact, catalog numbering, hash pin or draw sequence constrains a
  design, and nothing is converted or migrated; a running world restarts
  from the founder on the new build. Each feature predeclares the re-pins it
  expects.
- Each spec declares its verification plan (benchmark profiles, mutation
  gate, slow tests) with one reason each, choosing the cheapest plan that
  answers the feature's question. The 2,000-tick goal profile does not
  register long-horizon effects; a feature whose question lives past 20,000
  ticks declares `goal-long`.
- Goal readings are the program's success evidence; a single reading is not
  proof. Lab runs are expensive and run only when a feature's own readings
  cannot answer its question.
- Track IDs organize durable areas of responsibility, not phases. The
  feature dependency graph is the execution order; the next-feature rule in
  `docs/workflow.md` picks from the priority list below.
- Findings carried from program 1 and not yet owned by a row: genome bloat
  at depth with size pressure off; reproduction possibly decoupled from
  condition; edge and VM barrier avoiders that fail live; memory visible only
  past 20,000 ticks. The unbounded steal request and the zero-energy live
  steals (2026-10-12 probe) are owned by T27.F03.

Priority order for new starts: T30.F03, T26.F01, T25.F10, T27.F01, T26.F02,
T27.F03, T30.F01, T30.F07, T30.F08, T25.F11, T30.F10, T25.F12, T29.F01, T29.F02, T29.F03,
T30.F02, T30.F04, T30.F05, T30.F06, T30.F09, T30.F11, T30.F12, T30.F13, T30.F14, T30.F15, T30.F16, T30.F17, T30.F19, T29.F04, T27.F02, T30.F20, T28.F01, T28.F02, T28.F03, T33.F01, T33.F02, T33.F03, T30.F21, T30.F22, T30.F23, T30.F24, T30.F25, T30.F26, T27.F04, T31.F01, T31.F02, T30.F27, T31.F03, T31.F04, T31.F05, T31.F06.

- T33 (simulation throughput) was placed on 2026-11-03 at the user's
  direction ("Make R1 a feature") from the
  [food growth performance note](strategy/food-growth-performance-research-2026-11-03.md),
  after the live world's tick traces showed Fruit recovery sampling taking
  36–45% of every tick. It continues the archived T24 and depends on no
  track: it changes no rule, so it does not wait on the debt payers that
  every new mechanism waits on. T33.F01 is the note's R1; the note's R2–R5
  are candidates in the track notes, not rows. Placing T33.F01 after T28.F03
  and before T27.F04 is an assistant proposal.
  T33.F02 and T33.F03 (sink weight table, sparse sink storage) were added on
  2026-11-04 at the user's direction ("Draft it now") after the
  [creature memory note](strategy/creature-memory-research-2026-11-04.md)
  and an independent Codex read attributed 54% of a 14 GB live heap to the
  fixed 136-slot sink catalog on every Graph node. Placing them after
  T33.F01 and before T27.F04 is an assistant proposal.

- T30.F21 and T30.F22 were added to the completed T30 track on 2026-11-04
  from a duplicate-code review, at the user's direction ("Anything we find
  in this session that should be a refactor should be handed off to a
  subagent for triage/adding to the roadmap"); T30.F23 ("Add T30.F23") and
  T30.F24 ("One sweep row") followed from the user's answers to its
  track-design review. The
  [design review](progress/readings/t30-f21-f22-design-review.md) records
  the triage. Placing the four after T33.F03 and before T27.F04 is an
  assistant proposal; all four are also dependencies of the remaining
  mechanisms' roots (F21 and F22 for debt, F23 and F24 by the user's
  scheduling choice). T30.F25 (drive census reads the genome's weights)
  followed from the third review ("Add a census row"); placing it after
  T30.F24 is an assistant proposal, and it is not a root.
  T30.F26 (patterns draw in a fixed order inside u16 bounds) was added on
  2026-11-05 at T30.F24's closure ("Add one T30 row (Recommended)") to pay
  that feature's two pattern accepts; placing it after T30.F25 is an
  assistant proposal, and it is not a root.
  T30.F27 (one arithmetic on every host) was added on 2026-12-08 at the
  user's direction ("create the roadmap row") after Linux CI moved census
  pins taken on macOS; it reopens T30. Placing it after T31.F02 and before
  T31.F03, so the re-pin lands before more pins are taken, is an assistant
  proposal. It is a dependency of the mechanism roots T31.F03, T31.F06,
  T32.F01 and T32.F03 (user, 2026-12-08: "Yes, make it a dependency
  (Recommended)"), from the debt-first requirement below.

- T32 is on hold (user, 2026-11-02: "I'm still not entirely convinced that
  T32 is a good idea and I'd like to save that until later to think about
  some more"). Its rows are out of the priority order, so the next-feature
  rule does not pick them; returning them to the order is the user's call.

- T32 (brain composition) was placed on 2026-11-01 at the user's direction
  from the [additive sink writes note](strategy/additive-sink-writes-research-2026-11-01.md),
  after the user found that every sink overwrites its target ("I *always*
  intended that the values being written to the sinks would modify the
  sink's value"); the user chose a new track and evolvable memory
  retention. F01 waits on T30.F17 and T30.F19 like every new mechanism.
  Ordering both rows first among the remaining mechanisms is an assistant
  proposal: every later brain row, T31's learners above all, evolves on
  the composition rule, and a learned change on edges that feed only a
  write overwritten before any read adjusts a value nothing reads.
  T32.F03 was added the same day at the user's direction ("Let's make it
  heritable") from the
  [stateful clock review](strategy/stateful-clock-review-2026-11-01.md):
  a stateful node steps once per pass, so its time constant follows the
  creature's action count; its clock becomes a heritable per-node choice.
  Placing it after T32.F02 is an assistant proposal.

- T31 (reward learning) was placed on 2026-10-29 at the user's direction
  from the [reward sources note](strategy/reward-sources-research-2026-10-29.md);
  the user chose the track, its design options and, after the
  [design review](progress/readings/t31-design-review.md), the intake row
  (a sensor rather than an outcome channel) and the split of brain-signal
  rewards into input (F04) and node (F05) rows.
  T31.F01 is measurement and depends on no debt payer, so it may start any
  time; F02 onward wait on T30.F17 and T30.F19 like every new mechanism.
  Ordering after T28.F02 is an assistant proposal.

- T29.F04 (body mutation rate) was added to the completed T29 track on
  2026-10-29 at the user's direction, after colour stayed at the founder's
  once T29.F02 put body genes on the brain's per-unit rate (user: "Yes,
  let's create a row for body rate setting"); it revises F02's shared rate,
  as T25.F10 revised T25.F02. It waits on T30.F17 and T30.F19 like every
  new mechanism. Ordering before T27.F02, whose readings need colour and kin
  tags that vary, is an assistant proposal.

- T27.F02 was moved after T29.F03 and T30.F05 on 2026-10-27 at the user's
  direction: "Move T27.F02 after T29.F03 and T30.F05 so all architecture
  debt is paid first". The review found that a priority position alone does
  not enforce this under the concurrent-start rule, so the user made it a
  dependency: T27.F02 and T28.F01 depend on T29.F03 and T30.F05, and on
  T30.F09 (added 2026-10-27, user: "like T29.F03 and T30.F05") and T30.F17
  (added 2026-10-29 with its debt G28, user: "Yes, add dependency") and
  T30.F19 (added 2026-10-29 with its debt G29, from the same requirement),
  and T28.F02 follows through T28.F01. Those chains cover every debt payer
  in `docs/architecture.md` section 5 up to G30. No remaining new mechanism can start
  before that debt is paid
  ([T27.F02 reorder review](progress/readings/t27-f02-reorder-design-review.md)).
  On 2026-11-04 the user extended those roots: "Add F21 and F22 to the
  roots", so T27.F04, T31.F02, T31.F03, T32.F01 and T32.F03 also depend on
  T30.F21 (G31) and T30.F22; after the second review the user also made
  them depend on T30.F23 and T30.F24 ("Make F23/F24 roots"), a scheduling
  choice since those two pay no debt.

- T30 (core boundaries) was placed on 2026-10-22 at the user's direction
  from the known debts in [`docs/architecture.md`](architecture.md) that no
  row owned, and trimmed to six rows the same day after a simplicity review;
  the same change made T27.F02 depend on T25.F11 (user) and entered T29's
  rows, missing from this order since that track was added. T30.F01 is
  ordered before T25.F11 so the genome refactors change a core read API
  rather than the frontend's copy of genome types, and T30.F07 (added
  2026-10-25 by user decision) moves the genome to its own module before the
  genome rows build on its old path; T30.F08 follows it, so the rows that
  extend creature construction (T25.F11, T25.F12, T29.F01) build on a
  record whose genome and birth caches are already private (assistant
  proposal, 2026-10-26). T30.F03 comes first (user, 2026-10-25):
  it refactors sensors onto explicit views now, rather than guarding the
  whole-creature and genome reads (G9, G20) until it lands, and T27.F02 and
  T29.F02 then put their new sensed state on those views; a row still ordered before its debt's
  payer extends the debt only as `docs/architecture.md` rule 3 of "Use this
  file" allows. The other rows follow
  T29 and precede T28, whose transfers build on T30.F02 and F06. These are
  scheduling preferences, not prerequisites (assistant proposal;
  [design review](progress/readings/t30-design-review.md)).

- T26–T28 were placed on 2026-10-20 at the user's direction from the
  [interaction features design note](strategy/interaction-features-design-2026-10-20.md),
  which records the user's decisions and the prior art. The rows are grouped
  by code surface so rows can run in concurrent sessions, reconciling shared
  catalogs at integration: wave 1 T26.F01, T25.F10 and T27.F01; wave 2
  T26.F02 and T27.F03; wave 3 T27.F02 and T28.F01; then T28.F02. T25.F10 (group
  genes cost as genes) was added to the completed T25 track the same day,
  because it revises T25.F02's size rule. The
  [T26–T28 design review](progress/readings/t26-t28-design-review.md) records
  the Codex plan-design-review and its dispositions.

- T25.F11 (sensor wiring as orthogonal mutations) was added to T25 on 2026-10-22 at the
  user's direction, from the
  [sensor wiring note](strategy/group-creation-unification-2026-10-22.md)
  and the [T25 intent audit](progress/readings/t25-intent-audit-2026-10-22.md):
  three mutation routes built groups by three rule sets, and the most
  frequent one built none, the gap T25 set out to close. Placed before
  T27.F02 (assistant proposal), whose goal-long run reads group counts.
  T25.F12 (learning as one type on edges and bundles) was added the same
  day from the
  [bundle learning note](strategy/bundle-learning-ownership-2026-10-22.md)
  and follows F11.

- T25 was placed on 2026-10-13 at the user's direction from the
  [edge groups and learning design note](strategy/edge-groups-and-learning-design-2026-10-13.md),
  after a live probe found that only the ring-shaped creature input became
  behavior while the multi-field creature sensors and whole-family bundles
  did not. The note's §8 contracts are what each spec owner reads; the track
  rows are authoritative. Version 3 of the note (eight features) followed
  three Codex review rounds and two rounds of nine Opus facet reviews on
  2026-10-13.
