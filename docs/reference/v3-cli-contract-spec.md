# V3 CLI Contract Spec

Reference specification for the minimal canonical v3alpha1 CLI contract.

Status: Active

Related references:
- `v3-startup-seeding-spec.md`
- `v3-server-api-protocol-spec.md`
- `v3-runtime-config-spec.md`
- `v3-tick-orchestration-spec.md`
- `v3-evolution-observability-spec.md`

---

## 1. Purpose and Scope

This document defines:
- minimal v3alpha1 CLI mode and ownership posture;
- canonical NDJSON event schemas for run output;
- required protocol-version field for CLI events;
- recipe save/load and recipe-backed sweep config metadata;
- determinism/testing expectations for fixture-stable CLI output.

This document does not define:
- server endpoint semantics (owned by `v3-server-api-protocol-spec.md`);
- internal runtime behavior contracts (owned by runtime/tick/reference specs);
- analysis/reporting algorithms beyond the recipe config contract.

---

## 2. CLI Mode (v3alpha1)

Canonical mode: local core runner.

Rules:
- CLI executes simulation directly through `v3-core` (no required server
  dependency for canonical run path).
- CLI startup and seeding behavior must align with
  `v3-startup-seeding-spec.md`.
- CLI config semantics must align with `v3-runtime-config-spec.md` and
  `v3-world-grid-spec.md`.
- Server HTTP/WS protocol version bumps do not automatically change the CLI
  NDJSON contract; CLI versioning changes only when this file's event/output
  contract changes.

Remote server-client mode is out of scope for this spec version.

---

## 3. Command Contract (Minimal)

Canonical command:

```text
v3-cli run --ticks <u64> --sample-every <u16> --seed <u64> [--config <path>] [--save-config <path>]
```

Rules:
- `--ticks` is required and must be `>= 1`.
- `--sample-every` defaults to `1` when omitted.
- `--sample-every` must be `>= 1`.
- `--seed` is required for deterministic replay and fixture reproducibility.
- `--config` is optional; the config file must be JSON with the same schema as
  the server startup request body (Section 4.1 of
  `v3-server-api-protocol-spec.md`), excluding the `seed` field (seed is
  provided via `--seed`). Malformed or missing config files are fatal errors.
- Recipes are partial or complete `SimulationConfig` JSON objects. Recursively
  merge objects over current defaults; arrays and all other values replace,
  including null. `{}` is valid. Unknown fields and invalid shapes are rejected.
  Startup ramp validation precedes normalization and startup overrides, using
  the same core resolver as server startup.
- `--save-config` writes the full effective config as readable JSON before the
  run starts, with or without `--config`. It excludes the run seed and NDJSON.
  Read, parse and write failures stop the run with a nonzero exit.
- Save/load regenerates the same tick-zero world only with the same run seed
  and locked code/dependencies/platform. A fixed world seed fixes terrain and
  fertility; food, founders and runtime still use `--seed`. Manual paint and
  evolved state are not part of a recipe.

Example (use an existing recipe with small dimensions):

```sh
v3-cli run --config world.json --save-config applied.json --seed 42 --ticks 1
v3-cli run --config applied.json --seed 42 --ticks 1
```

`bench --profile sweep --config world.json --seeds 11,22,33 --ticks 2000
--out sweep.json` uses the same resolver. Omitted width, height and founders
come from the recipe; explicit flags and `--food-coverage` override their
respective fields, followed by normalization/startup overrides. Without a
recipe, existing required sweep arguments and fixed-profile behavior remain.
`--config` is rejected for gate and goal. The full config seeds every run.
The report profile records `recipe_path` and effective `config_digest`;
requested founder count and dimensions match the normalized config. Actual
placement retains the passable-cell clamp. Omitted coverage is labeled
`recipe`, while explicit coverage reports the normalized applied value.
Different recipe digests cannot compare as the same profile. Recipe-free and
historical reports omit these metadata fields and keep existing comparisons.

From T12.F04, the standard `bench --profile goal` selects three built-in
recipe cases: Orchards in grassland/11, Canyon country/22 and Confluence/33.
Each executes once at 2,000 ticks (40,000 under `--profile goal-long`, its own
`goal-worlds-long-v1` profile and series) with production creature policies and full
goal observations, using that case's effective config and food-type count.
The profile identifies case name, recipe path, effective digest and run seed;
case-specific neighborhood/drift observations retain that attribution. Each
case also reports `reachable_structure_size_distribution` over its complete
final population; historical missing/null values are unavailable, not zero or a
distribution inferred from the evolved sample. The top-level distribution is
explicitly pooled across all final populations.
From T12.F04 every profile's persistence samples, taken on the same cadence
as `births_total`, also carry the run's cumulative applied behavior:
`typed_eats_total` per food type (applied Eat actions that consumed food),
`food_density_total` per food type (standing density from that tick's applied
growth summary), `moves_attempted_total`, `moves_blocked_barrier_total`,
`moves_blocked_total_by_cause` (every blocked move split by what blocked it —
`barrier`, `occupied`, `out_of_bounds` — straight from
`SimStats.move_actions_blocked_total_by_cause`; its `barrier` entry is the same
measurement as `moves_blocked_barrier_total`, and the object is absent, not
zeroed, in a report stored before it was carried),
`moves_blocked_avoidable_by_reader_state`,
`move_attempts_with_barrier_neighbor_by_reader_state`, and
`moves_blocked_barrier_with_barrier_neighbor_by_reader_state`. Each world-set
case observation carries the same end-of-run totals plus the fractions they
imply, each against its own denominator:

- `typed_eat_share[type]` — that type against every applied eat.
- `blocked_move_fraction` — barrier-blocked moves against every move
  attempted, over the whole population. A property of the map.
- `barrier_blocked_fraction_by_reader_state[state]` — the barrier-awareness
  reading:
  `moves_blocked_barrier_with_barrier_neighbor_by_reader_state[state]` against
  `move_attempts_with_barrier_neighbor_by_reader_state[state]`, so the
  denominator is that state's own moves made from a cell with a neighboring
  barrier — the only moves at which reading the barrier ring could change
  anything. The two states are rates and are comparable to each other; a state
  that never moved beside a barrier reads `Undefined`, and a barrier-free world
  reports no rate rather than zero.
- `avoidable_blocked_share_of_all_moves_by_reader_state[state]` — avoidable
  blocked moves of *any* cause, occupancy and edges included, against every
  move attempted by *every* genome. A share of all moves, not a per-state rate;
  the two states are not comparable to each other and neither is a
  barrier-awareness reading. The superseded first T12.F04 goal report
  carried this under `avoidable_blocked_move_fraction_by_reader_state`, which
  reads as unmeasured.

All of these fields are serde-defaulted; a report stored before T12.F04 is
unmeasured, not zero.

From T14.F02 the end-of-run per-case tracking block — and only that block, not
the checkpoint samples, which keep the field set above — also carries the
runtime counters the simulation already maintains: `typed_eats_failed_total`
(Eat actions that found no food, indexed by the food type the action named),
`mesh_dispatches_energy_exhausted_total`, `mutation_supply` (attempted, applied
and skipped events with the executed/reachable/unreachable/not-applicable
target split), `mutation_outcome_summary` and
`mutation_value_totals_by_operator` (the applied-behavior integer lifetime sums
of creatures carrying an applied birth mutation, keyed by operator), and
`predation` (attempted, transferred, rejected and kill totals with the
per-result breakdown). Every keyed block is ordered by its key, and each block
is absent — not zero — in a checkpoint sample and in a report stored before
T14.F02.

From T14.F05 terminal `WorldTracking` also carries an optional `cognition`
block, serialized directly under each world-set case alongside the other
flattened tracking fields. It copies cumulative `SimStats` counters:
`plasticity_updates_total`, `plasticity_changes_total`,
`hebbian_updates_total`, `hebbian_changes_total`,
`reward_modulated_updates_total`, `reward_modulated_changes_total` and
`shared_memory_writes_changed_total` (T25.F09 deleted
`plasticity_scale_snaps_total`, structurally zero after the birth clamp). The existing work-counter definition of
`plasticity_updates` is unchanged. Event semantics are defined in
`v3-evolution-observability-spec.md`; assignments, changed weights, and changed
memory writes do not establish useful learning or memory capability.

From T25.F06 every persistence checkpoint sample carries
`plasticity_census` beside `sensor_census`: `creatures`, `carriers`
(creatures with a learner, an edge's or a scale's, on a reachable node,
T25.F12),
`edges` rows `{learning, surface, edges, drift_sum, at_clamp}` for the four
(pathway, surface) cells, `edges_by_rule` and `edges_by_inheritance` rows
`{key, edges}`, every row present. Drift and at-clamp read initialized edges
only. The block is absent in samples stored before T25.F06. Since T25.F12 it
carries `edges_by_source` rows `{key, edges}` (`lone`, `own`,
`member_default`, replacing T25.F07's `edges_by_scope`) over edge learners
and `scales` rows `{inheritance, scales, drift_sum, at_bound}` (`darwinian`,
`lamarckian`, by `scale_learning`'s `lamarckian`), drift and at-bound (its
clamp) over initialized scale learners, every scale learner counted once
per bundle; edge drift and at-clamp read initialized edge learners only.
Since T25.F09 every drift is `|learned - birth|` (lifetime learning; a
Lamarckian edge's ancestral component no longer counts), and the block adds
`edges_by_retention` (every reachable edge learner by its retention) and
`scales_by_retention` (every scale learner by its own) rows `{key, count,
initialized, drift_sum, at_bound}` for the keys `none` (retention exactly
1), `1e-3`, `1e-2`, `1e-1` and `1` (the bin's upper bound on `1 −
retention`); drift and at-bound read initialized entries, and both lists
are empty in a block stored before T25.F09. Since T31.F01 the block adds
`edges_by_reward_source` rows `{reward_source, surface, edges}` (8 rows:
each outcome channel `energy_delta`, `action_success`, `damage_delta`,
`offspring_success` by surface `compute`, `sink`) over the reachable
reward-modulated edge learners, each surface's rows summing to its
`reward_modulated` `edges` row, and `scales_by_reward_source` rows
`{reward_source, scales}` (4 rows) over the reward-modulated scale
learners; every row is present, and both lists are empty in a block stored
before T31.F01.

From T26.F02 every persistence checkpoint sample carries `capacity`, the
living population's heritable energy capacity: `min`, `p10`, `median`,
`p90`, `max` (nearest-rank: the `q` percentile is the capacity at rank
`ceil(q × n)`), `mean`, and `at_min_fraction` and `at_max_fraction`, the
shares whose capacity equals `energy.capacity.min` and
`energy.lifecycle.max_energy`. It is `null` at extinction and absent in
samples stored before T26.F02. The case `energy_flows` block adds the
signed `capacity_upkeep` and `offspring_capacity_overflow`, absent before
T26.F02.

From T27.F02 every persistence checkpoint sample carries `signals`
(`signals-v1`): `version`, `creatures`, and per held signal channel a
`channels` row `{channel, writers, nonzero, mean, variance, writes}` —
the living creatures whose genome writes the channel on a reachable node
(a wired `WriteSignal(c)` sink or a `WriteSignal` whose `channel % 8` is
`c`), those holding `|value| > 1e-3`, the held values' mean and variance,
and the run's applied writes so far; every channel is present, zero use
included. It is `null` at extinction and absent in samples stored before
T27.F02. Each `sensor_census.world_inputs` row adds `read`, the living
creatures whose most recent mesh run resolved the key (the
`petri.tick.sensor_read` definition), and each `bundles` wiring
(`bundles-v3`) adds `sources`, its reachable bundles by source family
(`memory` or the input family a sensor source reads) with `bundles`,
`genomic_nonzero` and `members`.

Beside `goal_indicators.memory_sensitivity`, optional `structural_companions`
carries `per_seed` rows with `seed`, `final_creature_count`,
`reads_shared_memory`, `writes_shared_memory`, `has_stateful_compute_node`, and
`has_plasticity` (a plastic edge on either surface of a reachable node,
T25.F06). Each count uses the existing mesh-reachable
`structural_companions` predicate on every final living creature observed for
memory sensitivity. The four flags overlap; an observed empty population has
zero counts. They describe structural exposure, without an executed-path or
capability claim. The census is absent when memory sensitivity is unmeasured;
`cognition` is absent in checkpoints. Both additions remain absent when loading
historical reports. Existing sensitivity fractions, definition tokens,
temporal-memory readings, and comparison inputs are unchanged; these new
diagnostics introduce no regression floor.

The `goal-worlds-v1` profile runs exactly the checked-in recipes under
`experiments/worlds/`, one per seed, in the order those recipes are declared;
each recipe carries its own seed. A world-set profile whose seed list is not
that list, in that order, is rejected before the run starts rather than pairing
a world with another world's recipe or dropping one.

For `goal-worlds-v1`, a reference whose per-case block differs only in
`config_digest` is comparable: profile identity for that series excludes the
case list, so a recipe edit required by the standard-baseline contract never
discards a completed run. Each reference comparison then carries one entry per
current case with both digests, `inputs_changed`, `absent_in_reference` when
the reference never ran that case, and current/reference/percent-delta readings
for persistence, per-case work counters, typed eat share, blocked moves (the
whole-population share, both per-state barrier-block rates, and both avoidable
shares), lineage, memory, drift, neighborhood, and structure. An extinction tick is
reported as values with a null delta. Per-case entries carry no severity level;
the profile-total work counters keep the existing regression rule. Every other
profile difference, and any difference outside the case list, remains a hard
error.
There is no mandatory fourth Plains run or three-seed-per-recipe sweep set.
The new `goal-worlds-v1` series preserves `goal-v1` history and does not
compare across profile definitions. The short gate profile, its epoch and
numerical thresholds remain unchanged. Existing sample sizes, mutation floors
and observation budgets apply to the complete goal profile, not multiplied
per case. Public `--config` remains sweep-only; built-in goal recipes do not
permit arbitrary profile overrides.

Saved-world inspection (T12.F04):

```text
v3-cli world inspect --config <recipe path> --seed <u64> [--png <path>]
```

Rules:
- The recipe resolves over the production defaults through the same resolver
  `run` and the goal cases use: deep merge, ramp validation, normalization,
  then startup overrides. The goal profile additionally forces its own world
  size and founder count; the checked-in baseline recipes set neither, so the
  inspected map is the map that profile runs.
- The world is seeded and never ticked. Every reading is tick zero.
- Standard output is exactly one JSON object: recipe path, run seed, world
  width/height, edge mode, the effective `world_seed` with whether the recipe
  pinned it, `passable_connectivity`, founders actually placed, and per food
  type its index, name, effective energy per unit, fertile cells (effective
  tick-zero fertility above zero on a passable cell), that count as a fraction
  of every cell, mean fertility over those cells alone, cells holding food, and
  standing energy (seeded density times effective energy per unit).
- `--png` writes a two-panel preview: habitat on the left (barriers gray, the
  first two food types' effective tick-zero fertility blended as intensity) and
  tick-zero food density on the right, in the same colors. Both panels are
  downsampled by one integer factor chosen so each panel's longer side is at
  most 512 px, mean-pooling every layer including barriers: a block fades to the
  barrier gray in proportion to its walled fraction, so an entirely walled block
  is solid gray and one with no barrier keeps its habitat or food color.
- A missing or unreadable recipe, or one the resolver rejects, is a validation
  error that exits `1` and writes neither the readings nor the preview.

Exit codes:
- `0`: successful completion (run finished normally).
- `1`: validation error (malformed config, constraint violations, and other
  argument checks the command makes itself).
- `2`: runtime error (unexpected failure during simulation execution), and the
  clap usage error for an argument that fails to parse at all.

---

## 4. NDJSON Event Envelope

Each output line is a JSON object with required keys:
- `protocol_version`
- `event_type`

Canonical version:
- `protocol_version = "v3alpha1"`

Top-level unknown keys are not allowed in fixture-validated output for this
minimal contract.

---

## 5. Required Event Schemas

### 5.1 `run_started`

```json
{
  "protocol_version": "v3alpha1",
  "event_type": "run_started",
  "seed": 42,
  "ticks_requested": 1000,
  "sample_every": 25,
  "config_digest": "sha256:<lowercase hex>"
}
```

`config_digest` hashes the effective config actually seeded, using the server's
compact recursively key-sorted JSON SHA-256 encoding, not the input file bytes.

### 5.2 `tick_sample`

```json
{
  "protocol_version": "v3alpha1",
  "event_type": "tick_sample",
  "tick": 250,
  "population": 48,
  "mean_energy": 37.4,
  "reproduction_actions_attempted_total": 721,
  "reproduction_actions_spawned_total": 129,
  "reproduction_actions_rejected_total": 592,
  "mutation_events_attempted_total": 509,
  "mutation_events_applied_total": 321,
  "mutation_events_skipped_total": 188,
  "mutation_events_attempted_total_by_domain": {
    "Topology": 164,
    "Vm": 129,
    "Graph": 116,
    "InputRef": 100
  },
  "mutation_events_applied_total_by_domain": {
    "Topology": 102,
    "Vm": 83,
    "Graph": 74,
    "InputRef": 62
  },
  "mutation_events_attempted_total_by_operator": {
    "Topology.AddNode": 21,
    "Vm.VmInstructionMutation": 40
  },
  "mutation_events_applied_total_by_operator": {
    "Topology.AddNode": 13,
    "Vm.VmInstructionMutation": 25
  }
}
```

Mutation map-key rules:
- Domain map keys use stable domain strings (`Topology`, `Vm`, `Graph`,
  `InputRef`).
- Operator map keys use stable `Domain.Operator` strings (for example
  `Topology.AddNode`, `Vm.VmInstructionMutation`).

### 5.3 `run_completed`

```json
{
  "protocol_version": "v3alpha1",
  "event_type": "run_completed",
  "ticks_executed": 1000,
  "final_population": 46,
  "final_mean_energy": 36.1
}
```

Event semantics:
- `run_started` appears exactly once at run start.
- `tick_sample` is emitted at ticks `sample_every`, `2 * sample_every`, ...,
  plus the final tick if it is not already aligned to a sample boundary.
  Tick numbering starts at `1` (the first completed tick).
- `run_completed` appears exactly once at run end.

---

## 6. Determinism and Test Expectations

For fixed seed + config + tick budget in deterministic test mode:
- CLI NDJSON output must be reproducible for assertions.
- Event ordering is fixed: `run_started -> tick_sample* -> run_completed`.
- Numeric field semantics must map one-to-one with canonical runtime/tick/
  observability contracts.

Production-level determinism remains non-required by product policy; this
constraint is for harnesses and regression confidence.

---

## 7. Cross-Spec Ownership Map

- Startup policy and founder baseline: `v3-startup-seeding-spec.md`
- Runtime/energy/world config key defaults: `v3-runtime-config-spec.md` and
  `v3-world-grid-spec.md`
- Tick ordering and action semantics: `v3-tick-orchestration-spec.md`
- Required observability counters/reasons: `v3-evolution-observability-spec.md`
- Server transport APIs: `v3-server-api-protocol-spec.md`

This file remains canonical for minimal v3alpha1 CLI event/output contract.

---

## 8. Policy References

- Determinism scope is canonical in root `AGENTS.md`.
