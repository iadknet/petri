# T30 — Core Boundaries

**Status**: In Progress
**Last updated**: 2026-12-08
**Master**: [Program Roadmap](../roadmap.md)

## Goal

The code follows [`docs/architecture.md`](../architecture.md): `v3-core`
dependencies point down with no cycles, each concept has its one owner, and
the frontend reads a brain view the server owns rather than the genome's
internal layout. Every row pays known debts and changes no simulation
behavior in seeded worlds or benchmark pins, with two exceptions: T30.F26
fixes the server's pattern-apply removal order and the overflow at the
`u16` edge, and T30.F27 moves core's transcendental math off the host's
libm, which moves seeded trajectories once under a predeclared re-pin.

## Track Success Criteria

- [ ] `v3-core` follows the architecture's dependency order and named prohibitions, and none of the known debts this track's rows name remains.
- [x] The creature inspector, the sampler, the action log and the paint API read server-owned wire types whose frontend types are generated from, or tested against, the Rust types; no frontend file copies a core type or a config default or recomputes a genome rule.
- [x] Every row leaves seeded trajectories, populations and draw streams unchanged: any pin that moves is a defect. T30.F26's exception is the server's pattern-apply removal order and the draws for bounds past the `u16` edge, which no seeded world or pin reaches. T30.F27's exception is its predeclared re-pin: every pin that moves does so because a transcendental result changed in its last bits, and afterwards the same seeded run gives the same bits on macOS arm64 and Linux x86_64.

## Executable Features

- [x] **T30.F01 — Inspector Brain View** — Depends on: None
  - Goal: A person inspecting a creature sees its brain as the simulation applies it, every weight and learner resolved by the core, and the inspector and the paint tools read types the server owns, with no behavior change.
- [x] **T30.F02 — Brain Execution Stands Alone** — Depends on: None
  - Goal: A creature thinks, spends energy and dies exactly as before, its brain's execution owning its own state and drawing on one shared energy accounting, with no behavior change.
- [x] **T30.F03 — Sensors Read Views** — Depends on: None
  - Goal: A creature perceives exactly what it perceived before, from explicit views of the world and of each body, with no behavior change.
- [x] **T30.F04 — Config and World Without Cycles** — Depends on: None
  - Goal: Worlds are configured, painted and stocked with food exactly as before, by layers that build on each other in one direction, with no behavior change.
- [x] **T30.F05 — Genome Owns Its Analysis** — Depends on: None
  - Goal: Offspring mutate exactly as before, with every random choice drawn by mutation and every structural fact read from the genome's own analysis, with no behavior change.
- [x] **T30.F06 — Actions as Transactions** — Depends on: None
  - Goal: Creatures act exactly as before, each action resolved as one transaction whose single outcome the creature's history, its learning reward and the run's totals all read, with no behavior change.
- [x] **T30.F07 — The Genome Stands on Its Own** — Depends on: None
  - Goal: Offspring inherit and brains run exactly as before, with the genome a domain of its own beside the creature record rather than inside it, with no behavior change.
- [x] **T30.F08 — A Creature's Genome and Its Derived State Agree** — Depends on: None
  - Goal: A creature's genome and everything computed from it at birth are set together by construction and cannot drift apart, so tests build the creature they need instead of swapping genomes and resyncing caches by hand, with no behavior change.
- [x] **T30.F09 — Retire the Pre-Lab Experiments in Core** — Depends on: None
  - Goal: The two capability experiments placed in `v3-core` before the T22 lab rule, recruitment paths (2026-09-12) and T20.F01's discovery and ecological-opportunity assay (2026-09-25), leave core together with their goal indicator, CLI commands and the recruitment half of the slow tier, and the lab's reachability assays answer their supply, discovery and retention questions, with no simulation behavior change.
- [x] **T30.F10 — One Operator Catalog** — Depends on: None
  - Goal: Offspring mutate exactly as before, with each mutation operator defined once and selected and dispatched by one engine path for every domain, so adding an operator edits one catalog, with no behavior change.
- [x] **T30.F11 — Operators Report Their Own Edits** — Depends on: T30.F05
  - Goal: Offspring mutate exactly as before, with every Graph edit reporting what it changed and keeping its own container rules, so the engine never infers an edit by comparing genome copies, with no behavior change.
- [x] **T30.F12 — The Sink Catalog Is Whole** — Depends on: T30.F09
  - Goal: Every Graph node carries the full vote and parameter sink catalog by validation, not by convention, so no edit or reader handles a partial catalog, with no behavior change.
- [x] **T30.F13 — Censuses Live in Core, Summaries Follow Their Types** — Depends on: None
  - Goal: Every population census is computed once in core's readers and each benchmark sample block is declared once with its retention policy, so a new block is not wired by hand in five places and the summary keeps the same minimum, with no simulation behavior change.
- [x] **T30.F14 — The Inspector Reads Resolved Views** — Depends on: None
  - Goal: The creature inspector shows what the genome resolves, with the server forwarding core's facts and the frontend matching nothing the core already matched, with no behavior change.
- [x] **T30.F15 — One Definition per Population Statistic** — Depends on: T30.F13
  - Goal: Mean energy, clade entropy and mean capacity each have one definition in core's readers, so the benchmark report, the server, the NDJSON stream and telemetry never disagree on the same quantity, with no simulation behavior change.
- [x] **T30.F16 — World-Input Keys Name Their Food Type** — Depends on: T30.F13
  - Goal: Every world-input count that leaves core is keyed by its food type as well as its family, so two food types' counts never share a key or overwrite each other, with no simulation behavior change.
- [x] **T30.F17 — The Genome Owns Its Nodes** — Depends on: T30.F11
  - Goal: Offspring inherit, mutate and run exactly as before, with a genome's brain nodes changed only through the genome's own operations, so no reader, lab probe or test can add, remove, reorder or rewrite a node behind the inheritance mapping, with no behavior change.
- [x] **T30.F19 — The Config Panel Reads Core Defaults** — Depends on: None
  - Goal: A person resetting a config field gets the simulation's own default, and the panel's founder-size text shows the core's founder unit counts, both read from a projection the server owns, so no default or anchor is copied by hand, with no behavior change.
- [x] **T30.F20 — One Input Vocabulary** — Depends on: None
  - Goal: A creature senses exactly what it senses today, with every brain input declared once in core's contracts and the mutation sampler's buckets, the readers' input-use families, the server's wire input keys and the inspector's input labels derived from that one declaration, so adding an input is one edit and no list can drift from another, with no behavior change.
- [x] **T30.F21 — The VM Instruction Describes Itself** — Depends on: None
  - Goal: Brains run and offspring mutate exactly as before, with each VM instruction's operands and effects declared once by the genome, so the genome's analyses, the execution trace, the mutation field walk and the lab's readings read one declaration and a new opcode cannot be left out of any of them, with no behavior change.
- [x] **T30.F22 — The Lab Breeds as Births Do** — Depends on: None
  - Goal: Offspring bred by the lab and by the birth reader mutate through the same step a production birth runs, owned by the birth constructor, rather than through hand-copied calls to the mutation engine, so a change to how births mutate reaches those readings by construction, with no simulation behavior change.
- [x] **T30.F23 — One Context per Brain Dispatch** — Depends on: None
  - Goal: Brains run, spend energy and learn exactly as before, with every node dispatch reading one runtime-owned context in place of the same eleven arguments threaded through each execution mode and backend, so a new input to brain execution is one edit, with no behavior change.
- [x] **T30.F24 — Small Shared Rules Kept Once** — Depends on: None
  - Goal: Creatures sense, mutate and are painted, observed and traced exactly as before, with each of several small rules (a visible neighbour, the VM operators' node lookup, the cohort setup the mutation readers share, a pattern's bounds, the food-plane layout, the run's trace identity and the server's test frames) written once where it is copied today, with no behavior change.
- [x] **T30.F25 — The Drive Census Reads the Genome's Weights** — Depends on: None
  - Goal: A person reading the drive census sees every drive path a creature's genome carries, each bundle member counted and signed by the weight the genome composes for it rather than by its own modifier alone, so a member the bundle carries is no longer missed or miscounted, with no simulation behavior change.
- [x] **T30.F26 — Patterns Draw in a Fixed Order inside u16 Bounds** — Depends on: T30.F24
  - Goal: A pattern applied to a paused live world places its barriers and removes the creatures it covers in the same order every time it is applied with the same seed, and a pattern whose bounds reach past the last addressable cell draws inside them instead of overflowing, with every seeded world's terrain unchanged.
- [ ] **T30.F27 — One Arithmetic on Every Host** — Depends on: None
  - Goal: A seeded world run on an arm64 Mac and on an x86_64 Linux machine produces the same creatures, energies and censuses bit for bit, because core computes its transcendental math through one implementation instead of each host's own library, so CI on Linux checks the same pins a developer's Mac does; trajectories move once, under a predeclared re-pin.

## Notes for AI Agents

- Placed 2026-10-22 at the user's direction from the architecture's debts
  that no row owned; trimmed from ten rows to six the same day after a
  simplicity review (user). The
  [design review](../progress/readings/t30-design-review.md) records the
  challenges. Debts each row pays: F01 G17, G22 (paint); F02 G7, G8, G16;
  F03 G9, G14 (sensor caches), G20; F04 G10, G11; F05 G2 (routes and jumps),
  G12, G15, G23; F06 G18, G19, G22 (action log); F07 G24, G25, G26; F08 G27; F17 G28. Every row is
  behavior-preserving in the T25.F01 shape. On 2026-10-25 an architecture
  review added G22–G25 and F07 (user decisions: F07 moves the genome; paint's
  wire types join F01; F06 stays one row in two halves), and on 2026-10-26
  G26 (user: F07 also moves the census readers).
- F01 projects today's applied semantics, not a future model: a scale whose
  contributors differ in rule, rate, reward source and trace, and
  `DirectionPair` fact members outside the scale, are shown as they run and
  are its preservation cases; T25.F11, T25.F12 and T29.F02 change the view
  with their semantics. The core resolves member pattern, composed weight
  and learner initialization through read APIs, so the frontend's copies
  (`memberPattern`, `learnerInitialized` in `frontend/src/components/inspector/`)
  are deleted, not moved into the server. Frontend types are generated with
  `ts-rs` in `v3-server` (user, 2026-10-25, from the tooling research in the
  [design review](../progress/readings/t30-design-review.md)): a Rust test
  renders the declarations and compares them with committed files under
  `frontend/src/types/generated/`, rewriting them only on an explicit flag;
  64-bit integers render as `number`, and Biome formats the output. Since core
  types do not derive `TS`, a core struct inside a wire type fails to compile;
  each `#[ts(type)]`, `#[ts(as)]` or `#[ts(skip)]` is a review item. The spec
  owner decides whether core's exempt types (`Direction`, `Position`, the id
  types, the config schema) get a feature-gated derive or a server mirror. A
  proof of concept comes first on the internally tagged `ServerMessage`, the
  `[f32; N]` fields serialized with `serialize_with`, and the
  `skip_serializing_if` fields (`#[ts(optional)]`). It covers the sampler route too
  (`v3-server/src/transport/sample_assembler.rs:162`), and gives paint's API
  server-owned wire types in place of `PaintTool` and `PaintStats` (G22).
- F02 moves the energy primitives below runtime, moves runtime's state types
  (`GraphRuntimeState`, `DispatchRecord`) out of the creature record, and
  splits traces so runtime keeps brain-execution records and the simulation
  composes tick records around them. Mutation reads the parent's dispatch
  history through a narrow query, resolved lazily as today
  (`simulation/actions/reproduction.rs:392` already passes it explicitly),
  whose type is a contracts- or mutation-owned view of executed nodes: once
  `DispatchRecord` is runtime's, `mutation::reachability` cannot import it.
  F02 and F06 both change `ledger/mod.rs` (formerly
  `simulation/energy_accounting.rs`) and the action energy flooring in
  `simulation/tick.rs`, and F02 and F03 both change
  `creature/state.rs`; concurrent sessions reconcile those files at
  integration.
- F03 keeps the sensor caches computed once per birth (`163a68b0` added them
  for speed); the declared and wired key sets and the perception
  requirements sensors read from the genome today move to genome analysis,
  which returns contracts keys, or `WorldKeySet` (`sensors::reads`) moves to
  contracts (G9), since the genome imports only contracts.
  F03 and T29.F01 both touch `CreatureState` construction; concurrent
  sessions reconcile that file at integration.
- F04 makes pattern parameter types config data and moves `splitmix64` to
  contracts.
- F05: route resolution and VM jump targets become genome analysis; the
  parseability gate moves into the genome; mutation picks slice anchors and
  calls the existing deterministic slice functions with the same
  `gen_range` call, so draws do not move. The program edits mutation applies
  today, splice and insertion with jump-reference repair
  (`splice_program_with_reference_repair`, also used by
  `mutation::topology::routing`), and the register-count resize with its
  admissible-width predicate and program canonicalization
  (`register_count_moves`, `apply_register_count_mutation`), and the
  dormant-tail copy with its terminal classification, conditional `Halt` and
  copied-instruction provenance (`copy_span_to_dormant_tail`, which commit
  `ba806236` keeps whole so jumps and fall-through never enter the copied
  span), and the route composition that calls that repair through gate
  writes (`add_gate_write`, `apply_add_route_target`,
  `apply_add_feedback_route` in `mutation::topology::routing`) become
  genome-owned edit operations with their semantics unchanged;
  mutation supplies the sampled indices and direction, and all other sampling
  stays in mutation (G23). F05 also deletes the test-only samplers
  `VmOperator::random` and `TopologyOperator::random`
  (`WORKAROUND(T30.F05)`, accepted by T25.F08, T25.F11's unpaid accept), so their distribution
  tests draw through the engine's sampler over the enabled catalog (user,
  2026-10-27: "Add the VM/Topology test-only sampler cleanup to T30.F05's
  scope"). When the gate moves into the genome, it carries
  `apply_gated`'s graph-validation and rollback contract
  (`mutation/engine/mod.rs:581-607`; the T25 design note requires the check
  after every event in every domain), and F05 removes only the checks shown
  redundant because an owner edit in `genome/node_edit.rs` already enforces
  them before writing; operators that rely on the restore
  (`add_bundle`/`add_sensor` errors and `RetargetBundle`'s skip mapped
  after their draws) keep their draws in order (user, 2026-10-27, from the
  same audit). The program edits move into named `genome/` submodules
  (about 1,900 lines leave `mutation/vm/operators.rs` and
  `mutation/topology/routing.rs`), not into `genome/mod.rs`, already about
  1,140 lines; F05's spec names them (user, 2026-10-29, from an
  architecture check-in).
- F06 moves the per-action executors, action energy flooring and the
  removals actions cause from `simulation/tick.rs` into mechanics with
  narrow inputs (no whole `Simulation`), composes action costs there with
  the body supplying factors (today's `CreatureState::move_effort`), and
  returns one applied result per action, a contracts type carrying the
  outcome kind and the attempt effort (the simulation interprets outcomes
  under rule 1 and the creature's log only stores them, so the result is a
  shared contracts value, as `ActionType` already is), from
  which the action log, the reward success count and run totals derive with
  today's classifications. Attempt effort stays charged on a rejected give
  or steal (T27.F03). Action deaths, upkeep deaths and paint eviction reuse
  one removal-settlement path (`simulation/simulation.rs:102`), with no
  observation logic pulled into mechanics. Delayed deliveries and
  world-update removals stay lifecycle records, not action results. The
  action log reaches the frontend through a server-owned wire type built from
  the applied result (G22); if F06 lands before F01's generator, it ships that
  wire type with a parity test the generator later replaces. F06 lands in two
  implementation passes under one spec, the gate run after each with pins
  unchanged and one closure: first the executors with narrow inputs and the
  cost composition, then the one applied result and the records derived from
  it (user, 2026-10-25). The per-tick reproduction RNG derivation in
  `simulation/tick.rs` stays as the tick's design (`docs/architecture.md`
  section 4), not a workaround (user, 2026-10-26). It overlaps T27.F02,
  T28.F01, T29.F01 and T30.F02 in action and reproduction code; whichever
  lands later extends the applied-result path.
- F07 moves `creature/genome/` to a top-level `genome/` with a crate-wide
  import rewrite and no compatibility re-exports, and deletes the import
  checker's special case for the old path (G24). It also moves
  `v3-core/src/bin/profile_ticks.rs` into `v3-cli` with its `dhat-heap`
  feature and `dhat` dependency, where the per-binary telemetry flag then
  applies, and deletes the checker's `bin/` skip (G25, user, 2026-10-25). It
  moves the census readers `plasticity_census`, `sensor_census`, `drives` and
  `ring_rules` from `creature/` into `neighborhood/` and deletes the checker's
  hand list of them (G26, user, 2026-10-26). It touches the import lines
  of every row that edits genome code, so it lands while no such row is in
  flight.
- F08 comes from the T30.F03 design-lens step-back (user, 2026-10-26:
  "encapsulate finalized genomes and their derived state behind
  construction operations, so fixtures stop swapping genomes and resyncing
  caches by hand"). `CreatureState`'s genome and its birth-derived state
  (the `cached_*` fields and the learned runtime built from birth seeds)
  become private behind read accessors, so the record's documented "genome
  is immutable after creation" is enforced rather than stated (G27). Tests
  that swap a genome today (about 50 writes in 13 files across `v3-core`,
  `v3-cli` and `v3-server`, among them `final_action_observation_*` in
  `simulation/tick.rs`, whose swap leaves the perception cache stale) build
  the creature through a construction operation instead, and tests that set
  a cache no genome has (`cached_genome_size = 4` in
  `simulation/tick/tests/{energy_accounting,phase0}.rs`) build a genome
  with that property. No constructor accepts derived state apart from the
  genome it derives from: `new_with_cached_fields` (`creature/state.rs`),
  which takes complexity, size and reachability as independent arguments
  and whose unit test keeps values no genome has, is replaced by an owner
  operation that establishes the correspondence, so the no-mutation
  reproduction fast path may still reuse its parent's analyses, and that
  test is replaced. F08 changes no
  birth path: T29.F01 later replaces the constructors F08 routes through
  with one birth transaction (G4), and T30.F02 moves `GraphRuntimeState`
  out of the record (G8); both edit `creature/state.rs`, and concurrent
  sessions reconcile it at integration.
- F09 was added on 2026-10-27 at the user's direction, paying T25.F11's
  unpaid accept on `neighborhood/recruitment_paths`: asked at T25.F11's
  closure whether to move the experiment to `v3-lab` or retire it, the user
  answered "Propose retiring the recruitment-paths slow tier instead of
  moving it", then "Add the T30.F09 retirement row as drafted". The design
  review then found T20.F01's discovery assay (`neighborhood/opportunity`,
  added `a0939c050` on 2026-09-25, before the lab rule `496245d24` on
  2026-09-28) in core with no payer; the user widened F09: "Widen T30.F09
  to retire the T20.F01 discovery experiment and the input-opportunity
  command too". F09 deletes `neighborhood/recruitment_paths` and
  `crates/v3-core/tests/recruitment_paths.rs`; the goal profile's
  `recruitment_paths` indicator and its wall-clock field (`v3-cli`
  `bench/profiles.rs`, `indicators.rs`, `run.rs`, `schema.rs`,
  `artifacts.rs`); the `recruitment` and `input-opportunity` CLI commands
  (`v3-cli/src/recruitment.rs`, `opportunity.rs`, their `main.rs` arms and
  measurement readings, and their names in `v3-telemetry`'s command list);
  `neighborhood/opportunity`'s assay, discovery, fixtures and verdict; the
  recruitment line of `make rust-test-slow` and the `recruitment_paths`
  invocation in `make rust-test-temporal-fixtures`. The authored
  controllers and `Family` (`opportunity/controllers.rs`), which the lab's
  comparator, calibration and evaluation use, move into `v3-lab`, with one
  shared Ring-wiring operation that both `controller()` and
  `barrier_comparator` (which today repeats the Ring construction by hand)
  call, their reference indices, constants and genomes unchanged. The
  workflow's slow-tests row keeps only the lab half, and
  `docs/progress/benchmark-series.json` records the dropped block under
  `counter_definition_changes`. Past readings stay as history. The goal
  summary's shape changes; simulation trajectories do not
  ([F09 design review](../progress/readings/t30-f09-design-review.md)).
  F09 also deletes `GraphMutator::apply`'s default-`SensorContext` shim
  (`mutation/graph/mod.rs:290-310`), whose only non-test caller is
  `recruitment_paths/qualification.rs:81`.
- F10, F11 and F12 were added on 2026-10-27 at the user's direction from a
  post-closure refactor audit of the areas T25.F11 rebuilt: "Draft rows A,
  B and C in T30, the T30.F05/T29.F01 note lines and the F09 shim note".
  Each is behavior-preserving in the T25.F01 shape: any pin that moves is a
  defect, and a finding that a skip path fires on production genomes (so
  removing it would move draws) is a blocker for the user.
- F10: each operator is defined once. Today every operator is defined in
  its domain enum and again in the flat `MutationOperator`
  (`mutation/types/mod.rs:239-620`), mapped by three free functions
  (`topology_operator_key`, `vm_operator_key`, `input_ref_operator_key` in
  `mutation/engine/mod.rs:688-750`) and a Graph method, and the engine's
  `apply_mutations_on_units` (`mutation/engine/mod.rs:120-370`, carrying
  the area's only `too_many_lines` allowance) repeats selection and
  dispatch once per domain. `MutationOperator` becomes a nested enum
  (`Graph(GraphOperator)`, …) from which domain and key derive, and one
  generic selection and dispatch serves every domain with its draws in
  today's order. T25.F12 adds report fields to this path, so F10 is ordered
  before it.
- F11 (closed 2026-11-01): Graph edits report the node they add or remove,
  bundle members merge in one pass per sink, and `BundleCreations` with the
  genome-owned wiring keys replaces the positional count arrays.
- F12: the sink catalog is validated. `with_output_sinks`
  (`genome/cgp/container.rs:534-541`) accepts any list and neither
  `validate_graph` nor parseability checks it, so `hosts`/`hosts_kind`, the
  present-sink filter in `plans`, `Option`-returning `sink`/`site_sink`,
  `insert_member`'s `expect`, `can_add_edge` and `RetargetBundle`'s two skip
  orders all handle partial catalogs production never builds. Validation
  requires the full catalog, sinks are found by index, and that hosting
  layer is deleted. F12 follows F09 (ordering; corrected 2026-10-28 at
  F09's Plan: `recruitment_paths/fixtures.rs:535` rebuilds the full catalog
  with moved edges, so no non-test builder of a partial catalog exists).
- F13 and F14 were added on 2026-10-27 at the user's direction from a second
  refactor audit (the T25.F11 areas in `v3-cli/src/bench/`, the server
  transport, the frontend inspector and telemetry): "Run the fix pass
  (items 1-7) through the implementer with make check and merge, then
  draft the roadmap rows and notes and run their track-design review".
  Both are behavior-preserving in the T25.F01 shape; F13 may change the
  benchmark summary's shape and records that under
  `counter_definition_changes`
  ([F13–F14 design review](../progress/readings/t30-f13-f14-design-review.md)).
- F13: the bundle census moves to core. `v3-cli/src/bench/bundles.rs:79-200`
  counts bundles in the CLI, against `docs/architecture.md`'s readers
  owner, and its ring row repeats counts `neighborhood/ring_rules.rs:228-277`
  makes; the carry threshold is defined twice (`neighborhood/drives.rs:24`,
  `ring_rules.rs:37`) and the bundle-index conversion three times
  (`bench/bundles.rs`, `ring_rules.rs`, `v3-server/src/transport/brain.rs`).
  It becomes `neighborhood/bundles.rs` with one threshold and a Graph
  iterator over `(BundleId, &Bundle)`, which `ring_rules` reads. The rule
  is that every population calculation in an outer crate (`v3-cli`,
  `v3-telemetry`, `v3-server`) moves to readers with its current numerical
  definition, so those crates only format core results for export or the
  wire; F13's spec inventories them at Plan time. Known today, besides
  telemetry's `Census::of` (`v3-telemetry/src/metrics.rs`) and the server's
  `PopulationCensus` (`v3-server/src/state.rs`):
  `SensorCensus::observe`, `bucket_surviving_clades` and
  `GestationTracking::observe`'s pending-birth fold (`bench/tracking.rs`);
  `CapacityDistribution::of` (`bench/capacity.rs`, also serving exchange
  shares); `clade_diversity`, `structural_companions_census`,
  `generation_distribution` and `structure_size_distribution`
  (`bench/indicators.rs`); `structure_means` (`v3-cli/src/lib.rs`); and the
  population and clade census `OccupancyGrid::observe` delegates to
  `v3-core/src/kernel/occupancy_grid.rs`, outside the readers owner. Also in F13: a per-sample block is today added in five places by
  hand (the `PersistenceSample` field, `PopulationReadings` and the
  transfer in `PersistenceAccumulator::observe` in `bench/tracking.rs`, the
  list in `persistence()` and `KEPT_SAMPLE_FIELDS` in `bench/artifacts.rs`),
  and `KEPT_BUNDLE_FIELDS` repeats part of the `Bundles` struct. The sample
  blocks become one composed record carried through observation and
  accumulation, each block declaring its retention policy, and the
  keep-lists derive from that policy: the deliberate exclusions (`rows`
  kept only at the last checkpoint by `keep_sample`, fields of
  `PersistenceSample` the summary omits, `81ab1cf7d`) and the telemetry
  commit rule's minimum summary are unchanged.
- F14: `http/creature.rs` (`upstream_slots_read` and the payload and
  custom-output slot walks) walks programs the genome's `mesh_annotations`
  already walk, and counts a declared `UpstreamSlot` as read where
  `UpstreamBus` counts only fields read; it also scans every Graph edge
  and VM instruction, where `mesh_annotations` uses live VM slices and
  `cgp_mesh_annotations` the wired Graph surface. The slot sets become
  genome annotations under the annotations' liveness rule, for both bus
  references: a slot counts when a live read reaches it, so an unused
  declaration or a dead read no longer adds a diagnostic slot. That is a
  correction to the inspector's diagnostics, recorded in F14's spec; it
  changes no simulation behavior. `birth_coordinates`
  (`genome/cgp/container.rs`) matches members to coordinates but sends only
  `present`, so `EdgeBundleList.tsx` matches them again by coordinate;
  each coordinate carries its member's location. `BrainContext`
  (`transport/brain.rs`) is mirrored and compared field by field in
  `useCreatureDetailResource.ts`, so a new field would be ignored; the
  server sends a context identity the client compares whole.
- F15 and F16 were added on 2026-10-28 at the user's direction to pay
  T30.F13's two unpaid accepts, proposed at its closure: "Plan the two payer
  rows (paired definitions R4–R6, and the food-typed world-input wire keys
  R11 with its sibling) with the track-design review"
  ([F15–F16 design review](../progress/readings/t30-f15-f16-design-review.md);
  audit rows in [T30.F13's readings](../progress/readings/t30-f13.md)).
  Neither changes a trajectory, population or draw; each changes named
  outputs on purpose, so its spec lists every pin literal it moves with the
  reason, and any other moved pin is a defect.
- F15: T30.F13 kept two definitions side by side in readers, each marked
  `WORKAROUND(T30.F13)`: mean energy (`PopulationCensus::mean_energy`, an
  `f64` sum, for the benchmark sample; `mean_energy_live`, an `f32` sum, for
  NDJSON, the CLI run's `final_mean_energy` (`v3-cli/src/lib.rs`), server
  status and health, `petri.tick.mean_energy` and the viability gate), clade
  entropy (`CladeCensus::entropy_nats` in lineage-id order for the sample
  and `lineage_diversity`; `effective_lineages_live` over ascending counts
  for the server's `lineages_effective`) and mean capacity
  (`distributions.rs`'s sorted-order mean for the benchmark `capacity`
  block; `mean_capacity_live` in creature order for
  `petri.tick.mean_capacity`), all in `crates/v3-core/src/neighborhood/`.
  Each quantity keeps the benchmark's definition, so stored reports and the
  benchmark series stay comparable and the summary does not move; the live
  outputs read it, an `f32` wire field casting the `f64` result, and change
  by rounding only. The live functions and all six paired-definition
  markers are deleted.
- F16: `WorldInputKey::as_key` (`contracts/inputs.rs`) is the family name
  and drops the food type, yet three outputs key counts by it, so
  `FoodHere{0}` and `FoodHere{1}` share a key: the server's
  `vm_live_read_world_inputs_current` (`v3-server/src/state.rs`, marked
  `WORKAROUND(T30.F13)`) and
  `mutation_added_node_world_inputs_total_by_operator` (`state.rs`), where
  one count overwrites the other, and telemetry's `petri.world_input` label
  on the same mutation counter (`v3-telemetry/src/metrics.rs`), whose
  `Families::nested` sums them into one family total, so that series splits
  into food-typed series and the exporter keeps summing equal labels. Telemetry's sensor census and the
  benchmark already key by `world_input_key_label`
  (`neighborhood/sensor_census.rs`). The food-typed label becomes
  `WorldInputKey`'s own transport key in contracts, every count that leaves
  core keys by it, and the readers' separate label function goes; F16's
  spec makes that key `as_key`, as for every other key type, and names the
  family-only key the inspector's fixtures use `family_name`. The wire and
  telemetry keys for food-parameterized families change (no compatibility
  aliases); the frontend's generated types are unchanged, since the maps are
  string-keyed. F11 also edits how the engine collects the added node's world
  inputs; concurrent sessions reconcile `simulation/stats.rs` at
  integration.
- F17: placed 2026-10-29 at the user's direction at T29.F02's closure
  ("Unpaid workaround: `CreatureGenome.nodes` is still public under a
  T29.F01 workaround note that no roadmap row pays for. A future row should
  make it private"). It pays the `WORKAROUND(T30.F17)` marker (accepted by T29.F01) on
  `CreatureGenome.nodes` (`genome/mod.rs`), T29.F01's audit row A11: the
  inheritance mapping's node indices hold only while node count and order
  change through genome operations, yet the field is writable (G28). Since
  T29.F02 explicit construction goes through `CreatureGenome::new`;
  deserialization (`GenomeFile::load`) is the other construction route. What
  remains is field access across core and the outer crates, and the writers
  outside genome, among them `neighborhood/mesh_execution.rs`, core census
  and input-use probes, and the lab's controllers and ablation
  (`v3-lab/src/controllers.rs`, `readings.rs`; `eval.rs`'s plasticity writer
  is test-only); the list is not exhaustive. The field becomes private
  behind genome operations and read accessors, readers keep their own probe
  and ablation policy, and the marker is deleted. F05 (G23 mutation edits),
  F11 (engine snapshots) and F17 all change the engine's genome handling, so
  they run in that order as dependencies rather than concurrently: F05 moves
  most of mutation's node writes into genome operations first, which
  shrinks F17's writer list (user, 2026-10-29, from an architecture
  check-in). F17's plan decides whether `InheritanceMapping`
  (`genome/learning.rs`) keeps positional node indices, sound once the field
  is private, or keys nodes by `NodeId`, which would not depend on node
  order. F17 also closes the gap that let G28 go unseen: its last task
  extends `scripts/architecture-check.mjs` to fail on a `pub` field of an
  invariant-bearing owner type (`CreatureGenome` at least; the spec owner
  sets the list), and the "Review alone checks the rest" sentence in
  `docs/architecture.md` section 5 names the new check.
- The master order puts F03 first (user, 2026-10-25), F01 and F07 before
  T25.F11, F08 after F07 (assistant proposal), F02 and F06 before T28, and
  F09 after F06 (assistant proposal), as preferences, not prerequisites.
  F09 is also a dependency of T27.F02 and T28.F01, like T29.F03 and
  T30.F05 (user, 2026-10-27). F10 precedes T25.F12 as a dependency
  (assistant proposal the user accepted with the row); F11 and F12 follow
  F09 (assistant proposal).
- F19 (user, 2026-10-29, answering "What should they point at?" for
  T29.F03's `WORKAROUND(T29.F03)` markers on the config panel's copied
  defaults, multiple choice "New roadmap row"): "Add a roadmap row for a
  server-owned default-config projection the panel reads, and key the
  markers to it. This needs a Codex track-design review on main before
  closing." Pays G29: the server serves the resolved default config and
  the founder's brain and body unit counts, with frontend types generated
  from the server's; every config-panel `defaultValue` and founder-size
  text reads them, as do the startup store's defaults
  (`frontend/src/stores/startupConfig.ts`: `createFoodType`,
  `defaultFoodShared`, `buildDefaultPreset`), and the `WORKAROUND(T30.F19)` markers at
  `MutationSection.tsx:11` and `EnergyLifecycleSection.tsx:50` go. Origin:
  T29.F03 audit row M2 and the design lens's step-back
  ([readings](../progress/readings/t29-f03.md)).
- F20 (user, 2026-11-02, answering T28.F01's round-1 `step-back:` on the
  input vocabulary, multiple choice "Prerequisite row first"): "Add a new
  row that repairs the input vocabulary and make T28.F01 depend on it. It
  gets a track-design review and is committed on main, then this run
  stops. F01 resumes after the repair lands." Pays G30: today the input
  catalog is kept as parallel hand lists that every new key edits together
  (`mutation/sampling.rs` `INPUT_BUCKETS`, the one sampling declaration
  since T27.F01; `neighborhood/input_use/catalog.rs` `Family` with its
  match arms per key, `input-use-v5`; `v3-server/src/transport/genome_wire.rs`
  `InputKey` with its match arm per key and the generated
  `frontend/src/types/generated/InputKey.ts`;
  `frontend/src/components/inspector/inputRefUtils.ts` labels), as the
  own-colour input (`abebb1754`, then `f0c0ed251` on the wire) and
  `UpstreamBus` (`cdf277859`, `9b6d452e6`, `c4a471e2e`) show. Done
  means: `contracts` owns one key vocabulary (a stable key per
  `InputReference` family and a catalog the sampler's bucket membership
  is derived from, with checks kept only for order, weights and draws),
  the readers' census keys and the
  server's wire keys are derived from it (the wire type stays
  server-owned, its TS generated; a frontend label map keyed by that
  vocabulary is tested against the generated key union so an unlabeled
  key fails a test), the mirror enums go along with their lab consumers
  (`v3-lab` `readings.rs` and `ladder/track.rs` match on `Family`), every
  pin, deterministic block,
  `input-use` reading and generated type is identical to main's except
  the `input-use` version string, and T28.F01's four slot keys can then
  land as one declaration. Origin: T28.F01 audit row A8 and Codex rounds
  R1-SB1/R2-1 ([readings](../progress/readings/t28-f01.md); [design review](../progress/readings/t30-f20-design-review.md)).
- F21 and F22 were added on 2026-11-04 from a duplicate-code review of the
  workspace (jscpd 5.4.2 token and semantic modes, similarity-rs overlap
  mode), at the user's direction: "Anything we find in this session that
  should be a refactor should be handed off to a subagent for
  triage/adding to the roadmap." The triage, the grouping into two rows,
  their ids, G31 and their placement are assistant proposals
  ([F21–F22 design review](../progress/readings/t30-f21-f22-design-review.md)
  records the triage of every candidate). Both are behavior-preserving in
  the T25.F01 shape.
- F21 pays G31: every per-opcode fact of `VmInstruction` is kept by hand in
  a separate match. The register written is `vm_register_write`
  (`genome/analysis.rs`) and again `written_register`
  (`runtime/traced_vm.rs`), whose `_ => None` arm would trace no register
  change for a new opcode that writes one; the registers read are
  `vm_register_read_mask`; the register fields are visited by
  `for_each_register_ref` (`genome/vm_edit.rs`) and walked again, with the
  other operand fields, by `mutate_one_instruction_field`
  (`mutation/vm/operators.rs`); shared-memory reads and writes are
  classified in `structural_companions` (`genome/companions.rs`),
  `derive_node_annotation` (`genome/mesh_annotations.rs`), `sensor_census`
  (`genome/sensor_analysis.rs`) and the lab's input-family walk
  (`v3-lab/src/readings.rs`), three of them behind `_ => {}` arms. T27.F02's
  `WriteSignal` (`038441a5d`) shows the cost: mesh annotations' wildcard
  left it unclassified until review remediation `0d497ec38` made that one
  match exhaustive; the other wildcards remain. Done means: the genome
  declares once, exhaustively over `VmInstruction`, each opcode's operand
  roles (register destination, register sources, the non-register operand
  fields) and effect classes (shared-memory read and write, output,
  terminal); the analyses, the register visitor, the trace's written
  register, the slot classifications and the lab's walk derive from it, and
  no remaining match classifies an operand or an effect behind a wildcard
  arm. The interpreter and its opcode costs (`runtime/vm.rs`), the
  sampler's `random_vm_instruction` and the server's wire mirror keep their
  own matches, since each is one owner's rule per opcode. The field walk
  derives from the declaration only if its draws stay byte-equal: today's
  field order and each opcode's own selection draws (`JumpIfZero`'s
  `gen_bool` among them); the spec inventories the remaining sites at Plan
  time.
- F22: two live routes that promise production births re-assemble
  birth's mutation step by hand. The lab breeds through
  `MutationEngine::apply_mutations_in` in `v3-lab/src/campaign.rs` `breed`
  and `readings.rs` `mutants` (a third call, `campaign.rs:1304`, builds a
  test's expectation), each passing the config's body ranges, sensor
  context and the parent's dispatch query as `creature/birth.rs` does; the
  birth reader `per_birth_result` (`neighborhood/births.rs`) does the same
  through `apply_mutations_on_units` on the subject's own chromosome
  counts. Birth then clamps the body into those ranges, which is how a
  changed bound reaches a body without a mutation draw (T29.F02,
  `52fe27e78`); none of the three copies clamps, so after a bound changes
  an unmutated gene stays out of range in their offspring, and a new
  argument or step reaches them only if someone copies it. Since the lab
  contract makes a knob the lab needs a finding for the owning track, not a
  core patch from lab work, F22 is a row. Done means: the birth
  constructor exposes the mutation step it runs (mutation under the
  config's ranges and sensor context, then the clamp) as one operation that
  birth, the lab's two live sites and the birth reader call; the spec
  inventories both engine entry points, and the drift walk's and the
  one-event screens' own supply policies (`neighborhood/drift.rs`,
  `mutation_effects`) stay as they are. The lab's `Events::add`
  (`summary.rs`) calls `ladder.rs`'s `add_keyed` instead of repeating it.
  A lab or birth-reader reading that moves is a defect unless the spec
  traces it to the clamp those routes now receive and records it.
- Dependencies (user, 2026-11-04, answering the review's F1 on the
  debt-first rule, multiple choice): "Add F21 and F22 to the roots". The
  remaining mechanisms' roots, T27.F04, T31.F02, T31.F03, T32.F01 and
  T32.F03 (T32 stays on hold; the edges hold whenever it returns), depend
  on F21 and F22, so the 2026-10-27 rule that every architecture debt is
  paid before the remaining mechanisms start holds unchanged. The same
  five rows also depend on F23 and F24 (user, 2026-11-05, after the
  round-2 review: "Make F23/F24 roots"). This is a scheduling choice, not a
  technical prerequisite: F23 and F24 pay no `docs/architecture.md` debt,
  and no remaining mechanism's spec adds a common dispatch input F23 would
  carry; the edges make every T30 refactor land before the remaining
  mechanisms start, so concurrent starts cannot skip them.
- F23 (user, 2026-11-04, answering the review's `step-back:` SB1,
  multiple choice): "Add T30.F23". Every node dispatch threads the same
  inputs (input references, node index, upstream slots, energy, energy
  consumed, shared memory and its previous tick, graph runtime state,
  sensors, runtime config, side outputs) as separate parameters through
  `MeshExecutionMode::execute_node` and its four modes
  (`UntracedMeshExecution`, `ObservedMeshExecution` in `runtime/mesh.rs`,
  `RecordingMeshExecution` in `runtime/traced_mesh.rs`, the input-use
  reader's `ReadRecording` in `neighborhood/input_use/reads.rs`, which calls
  both backends directly), `execute_vm_node`,
  `execute_vm_node_impl` (`runtime/vm.rs`), `execute_vm_node_traced`
  (`runtime/traced_vm.rs`), `execute_graph_node`, `execute_graph_impl`
  (`runtime/cgp/execute.rs`) and `execute_graph_node_traced`
  (`runtime/cgp/traced.rs`); `runtime/` carries 23 non-test
  `too_many_arguments` allowances (`mesh.rs` 6, `traced_mesh.rs` 4,
  `cgp/execute.rs` 3, `cgp/sources.rs` 3, `vm.rs` 2, `cgp/effects.rs` 2,
  `traced_vm.rs`, `cgp/traced.rs` and `cgp/tracer.rs` 1 each). New inputs
  edited several of these signatures together: `8f9c115c9` (T30.F02, the
  shared-memory width, every mode and both backends), `9e793b135`
  (T25.F06, learning per edge, the Graph interfaces), `3b3d8f8af` (T19.F02,
  live internal state). Done means: runtime owns one
  dispatch context, the world-facing reads (sensors, config, upstream
  slots) and the per-tick accounts (energy, shared memory, side outputs)
  borrowed for one dispatch, which the mode trait and both backends take,
  with each backend's own state (the Graph's runtime state, a trace sink)
  kept outside it; the allowances it makes unnecessary are deleted, and the
  spec says which of the 23 remain and why (the source-resolution and
  effect helpers in `cgp/sources.rs` and `cgp/effects.rs` carry other
  argument sets). No `docs/architecture.md` change: runtime already owns
  brain execution and its state. F21 and F23 both edit
  `runtime/traced_vm.rs`; concurrent sessions reconcile it at integration.
- F24 (user, 2026-11-04, multiple choice "One sweep row" for the review's
  small local duplicates): each item was confirmed in code by the
  [triage](../progress/readings/t30-f21-f22-design-review.md). It covers
  the VM operators' node lookup and backend guard repeated in 15 operators
  (`mutation/vm/operators.rs`; `applicable_indices` already selects VM
  nodes only); the `observe` prologue `neighborhood/input_use/mod.rs`
  repeats from `mutation_effects/mod.rs` (one-event config, recorded
  contexts and their extinction message, the founder cohort); the visible
  other-creature scan in `reduce_occupancy` and `rank_nearby_creatures`
  (`sensors/reducers.rs`), keeping the contract-visible candidate order;
  the bounds check and point tail in `patterns/{lines,noise,spiral,star}.rs`;
  the lock and running-state guard in `v3-server/src/http/paint.rs` and
  `pattern.rs`; the food-plane walk in `transport/view_assembler.rs`'s
  detail and overview payloads, with the plane-major layout
  `query/cache.rs` writes kept beside the planes; the run-identity
  attributes `v3-telemetry/src/trace.rs` and `windows.rs` each write; and
  the whole `WsFrame` literals, `StatusPayload` and `HealthPayload` among
  them, in two server test constructors (`query/projection.rs`
  `sample_ws_frame`, `transport/view_assembler.rs` `sample_snapshot`),
  which every new status or health field edits; production's
  `build_ws_frame` (`state.rs`) is not a fixture and stays as it is. Pins, draws, readings and wire output stay
  byte-equal. F21 and F24 both edit `mutation/vm/operators.rs`; concurrent
  sessions reconcile it at integration.
- F25 (user, 2026-11-05, after round 3's F1: "Add a census row"). The drive
  census (`neighborhood/drives.rs`, `observe_graph_node`) counts and signs a
  `Drive(K)` edge by `own_weight()`, which for a bundle member is only its
  modifier: the genome composes a member's weight as `scale * pattern +
  own` (`genome/cgp/bundle.rs` `compose`, read through `edge_weight` in
  `genome/cgp/container.rs`), and a `DirectionPair` set puts members on the
  drive. A member with zero own weight and a nonzero bundle term is missed,
  and one whose bundle term outweighs its modifier is signed wrong. The ring
  census (`neighborhood/ring_rules.rs`) already reads `edge_weight`. The
  drive count reads the genome's weight; the fan-out count keeps excluding
  members (T25.F03: a bundle's members are not a fan-out). This is the one
  T30 row whose readings move by design: the spec declares the corrected
  drive readings and the version bump from `drives-v2`, and every other
  reading, the simulation's trajectories and its draws stay byte-equal.
  Consumers are the goal summary's drives block (`v3-cli/src/bench/drives.rs`)
  and the drive gauges in `v3-telemetry/src/metrics.rs`. F25 is not a
  dependency of the remaining mechanisms (assistant proposal): it fixes a
  reader, which no mechanism builds on.
- F26 (user, 2026-11-05, at T30.F24's closure, choosing among "Add one
  T30 row (Recommended)", "Two separate rows" and "Stop F24 here"): "Add one
  T30 row (Recommended)", which accepted the proposal "one new T30 row:
  'Patterns draw in a fixed order inside u16 bounds' (a sorted point tail
  plus a u16 clip at generate_pattern's entry)". The title and both
  mechanisms are assistant proposals from T30.F24's spec owner; the user
  chose one row over two and over stopping. It pays T30.F24's two accepts
  (A11 and A12 in its [readings](../progress/readings/t30-f24.md)), whose
  `patterns/mod.rs` markers T30.F24's closure re-keys to
  `WORKAROUND(T30.F26)`. A11:
  `into_paint_points` returns cells in a `std` `HashSet`'s per-instance
  order, and through the server's pattern apply (`v3-server/src/http/pattern.rs`)
  that order orders `Simulation::apply_paint`'s creature removals (the
  removal-loss sum, carried-item settlement, the mutation-outcome baseline
  and the slot free list, hence later creature ids). A12: `noise`'s uniform
  and fill draws, `star::distribute_centers` and `maze` add `u16`
  coordinates that overflow for bounds whose far edge passes `u16::MAX`;
  the fBm branch already clips its own. Done means: the point tail returns
  points in ascending `(y, x)` order; `generate_pattern` clips the bounds
  into `u16` space once at entry, replacing the fBm branch's clip, and no
  generator sums a coordinate past `u16` (the clip allows an exclusive end
  of 65,536, so maze's south and east edges are computed as origin plus
  extent minus one, keeping cell 65,535); both markers are gone. No pin
  moves: seeding's `set_barrier` and the preview bitmap are order-free, and
  every bounds a caller passes already fits (seeding and the server clip
  with `clipped_to`), so seeded terrain, draws and `deterministic` blocks
  stay byte-equal. What changes is the server pattern apply's removal
  order, today not reproducible, and the draws for bounds no caller passes.
  The track Goal and its preservation criterion carry this exception (user,
  2026-11-05, after the row's design review F2: "Qualify the Goal
  (Recommended)", accepting "Qualify the T30 Goal and the criterion with
  F26's exception: the guarantee holds for seeded worlds and benchmark pins,
  and F26 fixes the server pattern-apply order and the overflow at the u16
  edge. The criterion stays checked."). It depends on T30.F24, which builds
  the shared tail and places the markers. It is not a dependency of the remaining mechanisms (assistant
  proposal): no mechanism builds on pattern order.
- F27 (user, 2026-12-08, after pull request 13's CI failed
  `census_pins`' crafted-population test on Linux, choosing between running
  that CI cell on macOS and ignoring the test off macOS, and asked whether
  to add a row for platform-independent math): "Let's do this for now and
  create the roadmap row. #[cfg_attr(not(target_os = "macos"), ignore)]."
  The title, the mechanism and the placement in T30 are assistant
  proposals. It pays debt G31. Evidence: on Linux x86_64 the crafted
  fixture's `sample` `mean_energy` reads 28.706559 against macOS arm64's
  28.706558, and `surviving_clade_profiles` row 7 reads 31.278238 against
  31.278234; GitHub's last `main` run (2026-10-29, `0960359c2`) had already
  failed two census pin tests and
  `the_body_supply_draw_stream_is_pinned` the same way. Which call site
  moves today's pins is not identified; no Linux host was available
  locally. Done means: every production transcendental call in `v3-core`
  goes through one pure-Rust implementation (the `libm` crate is the
  assistant's proposed candidate; the spec chooses), a check fails a new
  direct host call, the `WORKAROUND(T30.F27)` marker and its
  `cfg_attr(..., ignore)` in `crates/v3-cli/src/bench/census_pins.rs` are
  gone, `platform_digest` in `crates/v3-core/tests/viability.rs`
  (`322044823`) and its separate Linux x86_64 expectations are gone so each
  trajectory fixture has one digest, and the full test matrix passes on
  Linux x86_64 CI with pins taken on macOS arm64. The guarantee is scoped
  to those two targets at the locked dependencies: `SmallRng` picks its
  generator by pointer width, so other targets are outside it. The spec predeclares the re-pin: census pins, viability digests
  and the gate and goal epochs move, each only through a transcendental
  result's last bits. Throughput is read against the parent, since a
  pure-Rust routine may be slower than the host's on the brain hot path.
  [Design review](../progress/readings/t30-f27-design-review.md).
  It is a dependency of the remaining mechanism roots T31.F03, T31.F06,
  T32.F01 and T32.F03 (user, 2026-12-08, after the row's design review F1,
  choosing between "Yes, make it a dependency (Recommended)" and "No,
  exception for F27": "Yes, make it a dependency (Recommended)"), under the
  master's debt-first requirement.
- Verification (assistant proposal): each row gate with pins unchanged; F27
  declares `gate` and `goal` (the trajectory moves, so the goal epoch is
  re-read and re-pinned) and reads the gate's tick time against the
  parent's; F01
  adds the frontend's own tests and the type-parity test; F19 declares
  `none` (server and frontend only, no simulation trajectory); F20 declares `gate`
  (sampling and reader code whose draws and readings must stay byte-equal),
  and slow tests `run` when its migration changes `crates/v3-lab` files,
  `not run` otherwise. F21 and F22 declare `gate` and slow tests `run`,
  since both change `crates/v3-lab` and code on the birth or analysis path;
  F23 declares `gate` and reads the gate's tick time against the parent's,
  since it rewrites the dispatch hot path; F24 declares `gate` with slow
  tests `not run`, since it touches no `crates/v3-lab` file. F25 declares
  `gate` with the drives readings re-pinned by the spec's declared change
  and every other pin unchanged. F26 declares `gate` with slow tests `not
  run`: the gate's byte-equal blocks confirm the tick loop is untouched,
  while `recipe_seed_time_maps_are_pinned` confirms seeded terrain is
  unchanged, since the gate's default config generates no pattern; it
  touches no `crates/v3-lab` file.
