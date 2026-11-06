# V3 Server API and Protocol Spec

Reference specification for canonical v3alpha25 server HTTP/WebSocket contracts,
lifecycle transitions, and error semantics.

Status: Active

Related references:
- `v3-sensor-spec.md`
- `v3-startup-seeding-spec.md`
- `v3-world-grid-spec.md`
- `v3-runtime-config-spec.md`
- `v3-tick-orchestration-spec.md`
- `v3-evolution-observability-spec.md`
- `v3-server-query-projection-spec.md`
- `v3-cli-contract-spec.md`
- `v3-phenotype-spec.md`

---

## 1. Purpose and Scope

This document defines:
- v3alpha25 protocol-version posture;
- canonical HTTP endpoint contracts for simulation lifecycle, status/frame, and
  config read/patch surfaces;
- canonical WebSocket event envelope and payload mapping;
- lifecycle transition rules and state restrictions;
- canonical non-2xx error envelope and error-code mapping.

This document does not define:
- internal simulation execution logic;
- server-local projection publication, freshness, or spatial-index semantics
  (owned by `v3-server-query-projection-spec.md`);
- startup seeding policy details (owned by `v3-startup-seeding-spec.md`);
- world/runtime default tables (owned by `v3-world-grid-spec.md` and
  `v3-runtime-config-spec.md`).

Current viewport-transport addenda:
- overview transport is aggregate-only and intentionally omits predation-event
  payloads;
- paint responses return invalidation metadata, and the frontend follows with a
  viewport-scoped `GET /v3/simulation/snapshot` refresh rather than receiving an
  inline snapshot in the paint response.

---

## 2. Protocol Versioning

Version contract:
- `protocol_version` is required in all top-level HTTP responses and WebSocket
  event envelopes.
- Canonical value: `"v3alpha25"`.
- Breaking payload changes require protocol-version bump. `v3alpha25`
  (T31.F02) adds a modulation's `expectation_rate` and a learner's
  `expectation` beside its `trace` (the creature brain's `learner` and the
  `learning` poll's edges). `v3alpha24`
  (T27.F04) adds the input key `OwnSignals` (family `static`) and the
  sampled tick's `static_inputs.signals`. `v3alpha23`
  (T28.F03) adds the `world_barrier_diff` WebSocket event. `v3alpha22`
  (T27.F02) adds the `WriteSignal` sink and opcode, the `signal` write
  class, the creature detail's `signals`, a VM brain's `signal_channels`,
  each tick's `signal_writes`, and widens the `debug_perception` `nearby`
  array to 72. `v3alpha21`
  (T28.F02) replaced the action log's `food_type` with `material`
  (`{kind: "food", food_type}`, `{kind: "barrier"}` or `null`), added the
  `{kind: "barrier"}` carry slot and added the `world_barriers` WebSocket
  event for a barrier-only static change. `v3alpha20`
  (T28.F01) added the `PickUp` and `Place` kinds (`{"Directed":["PickUp",d]}`
  and `{"Directed":["Place",d]}` sinks, the `PickUpSlot` and `PlaceSlot`
  parameter fields, `WorldAction::PickUp { direction, slot }` and
  `WorldAction::Place { direction, slot }`, action types `PickUp` and
  `Place`, action-log results `SlotOccupied`, `SlotEmpty` and `NoRoom` and a
  pick-up's or place's `food_type`), the creature detail's `carried` slots,
  the status payload's `pick_up` and `place` last-tick counts, and the
  config's `energy.costs.handling_cost` and `energy.costs.load_per_slot`;
  the input keys `CarriedSlot0` to `CarriedSlot3` and the sampled tick's
  `static_inputs.carried`.
  `v3alpha19` (T29.F02) deleted the `chance` of the config's `mutation.capacity` and
  `mutation.share` blocks. `v3alpha18`
  (T25.F12) replaced the brain's member `scope` with `policy` and `credits`,
  made an edge learner carry one wire `Learning` and its `source`, and gave
  each bundle `scale_learning` and `member_default` slots (section 4.11).
  `v3alpha17` (T30.F14) made each bundle coordinate carry its member's
  location in place of `present` and the brain context an opaque identity.
  `v3alpha14`
  (T30.F01) replaced the creature detail's `genome`, `mesh_annotations` and
  `graph_weights` with `brain` and `learning` (section 4.11), made a sampler
  hop's `input_refs` flat records `{family, key, food_type?, slot?}`, added
  the graph trace's `temporal_committed` and gave every response a typed
  shape. The
  frontend's types are generated from the server's
  (`frontend/src/types/generated/`). `v3alpha13`
  (T27.F03) serializes a directed vote sink as `{"Directed":[kind,d]}`
  (`{"Directed":["Move",3]}` where `{"Move":3}` stood) in genome
  `ActionVote` sinks, `AddVote` instructions and trace `best` entries; a
  drive keeps `{"Drive":"Move"}`; the `StealEnergyAmount` parameter field
  is retired for `StealEffort` (`WorldAction::StealEnergy { direction,
  effort }`), and the creature detail carries the body's `steal_share` and
  `give_share`; the `GiveEnergy` action joins the catalog (`{"Directed":
  ["GiveEnergy",d]}` sinks, `WorldAction::GiveEnergy { direction, effort }`,
  action type `GiveEnergy`, action-log result `NoRecipient`), and the stats,
  health and WebSocket status payloads carry `give` beside `steal`, the
  three give totals and `give_actions_by_result`. `v3alpha12`
  (T27.F01) widened the `debug_perception` `nearby` array to 40: each
  slot's fields 7 to 9 are the seen colour where `lineage_match` and
  `phenotype_similarity` stood, and added the static input keys `OwnRed`,
  `OwnGreen` and `OwnBlue` a genome's `input_refs` may carry. `v3alpha11`
  (T25.F09) gave every genome `plasticity` config and every genome group a
  `retention`, always written. `v3alpha10`
  (T25.F07) gave every genome membership a `scope` (`"Edge"` or `"Group"`)
  and every genome group an `inherit_scale`, both always written, put
  `applied` on every `graph_weights` edge (a member's through the learned
  scale) and gave each scale a `learned?`. `v3alpha9`
  (T25.F06) moved `plasticity` from a genome compute node to each graph edge
  (`{source, own_weight, plasticity?, membership?}`), made `graph_weights`
  list every plastic edge beside the members with `applied?` and `learned?`,
  computed on every poll, and gave each graph trace sink `weighted_inputs`.
  `v3alpha8`
  (T25.F05) merged the three creature families into one genome key
  `{"World": "NearbyCreature"}` of 36 channels and replaced the
  `debug_perception` arrays `nearby_core`, `nearby_vitals` and
  `nearby_identity` with one `nearby` array of 36. `v3alpha7`
  (T25.F04) gave a genome group the `DirectionPair` shape
  (`{"DirectionPair": {"ref_idx", "pair"}}`) beside `Ring`, whose members
  `graph_weights` lists one entry each. `v3alpha6`
  (T25.F03) renamed every genome edge's `weight` to `own_weight` and gave a
  graph genome edge memberships and `groups`. `v3alpha5`
  (T11.F30) widened every vote vector to 30 (the three kind drives), added
  each pass's `best` and `bars`, the tick's starting `heading` and the
  creature detail's `heading`. `v3alpha4`
  (T19.F06) removed the graph trace's always-false `converged` and
  always-zero `stable_passes_count` and a retired `mutation` config key
  (a stored config carrying it is rejected), and added each hop's
  `decision_inputs` and the tick's `static_inputs.previous_outcome`.
  `v3alpha3` (T19.F04) introduced pass records, the vote-based termination
  reasons, and the VM trace without a metadata buffer.
- Server transport versioning is independent from the CLI NDJSON contract; a
  server bump does not automatically change the CLI protocol version.
- Documented v3alpha2 exception: food-density payloads and food config shape
  are migrated in-place to normalized `f32` semantics (`density: f32`,
  `world.food.shared.*`, `world.food.types[]`, and fertility layer targets)
  without a version bump, to keep core, server, and frontend aligned in one
  compatibility window.

---

## 3. Canonical State Model and Lifecycle Rules

Canonical server state enum:
- `idle`
- `running`
- `paused`

Lifecycle transitions:

| Endpoint | Allowed current state(s) | Result state | Notes |
| --- | --- | --- | --- |
| `POST /v3/simulation/startup` | `idle`, `running`, `paused` | `idle` | Re-initializes simulation to tick `0` on success. |
| `POST /v3/simulation/start` | `idle`, `paused`, `running` | `running` | Idempotent when already `running`. |
| `POST /v3/simulation/pause` | `running`, `paused` | `paused` | Idempotent when already `paused`. |
| `POST /v3/simulation/step` | `paused` only | `paused` | State-restricted endpoint. |

State restriction errors use `409 invalid_state_transition`.

---

## 4. HTTP API Contract

Base path: `/v3`.

### 4.1 `POST /v3/simulation/startup`

Request (conceptual v3alpha25 shape):

```json
{
  "seed": 42,
  "population": {
    "initial_creatures": 10000,
    "max_creatures": 100000,
    "founder_profile": "v3_alpha1"
  },
  "world": {
    "width": 1600,
    "height": 1600,
    "edge_mode": "wrap",
    "food": {
      "shared": {
        "growth_rate": 0.09,
        "spread_threshold_ratio": 0.8,
        "spread_density_ratio": 0.25,
        "recovery_spawn_rate": 0.01,
        "recovery_floor_ratio": 0.01,
        "max_density": 1.0,
        "occupancy_depletion": {
          "enabled": true,
          "deposit_per_occupied_tick": 0.08
        },
        "grazing": {
          "enabled": true,
          "factor": 0.5,
          "floor": 0.05,
          "recovery_ticks": 1000
        }
      },
      "types": [
        {
          "name": "Primary Food",
          "color": "#22c55e",
          "initial_density": 1.0,
          "initial_coverage": 0.54,
          "growth_inhibitor": 0.2
        }
      ],
      "fertility": {
        "enabled": true,
        "min_fertility": 0.0,
        "max_fertility": 2.0,
        "layers": [
          {
            "algorithm": {
              "PoissonBlobs": {
                "blob_count": 900,
                "min_radius": 5.0,
                "max_radius": 15.0,
                "falloff": 0.5,
                "seed": null
              }
            },
            "weight": 1.0,
            "target": "AllFoods"
          }
        ]
      }
    }
  },
  "energy": {
    "lifecycle": {
      "initial_energy": 20.0,
      "max_energy": 800.0,
      "energy_decay_per_tick": 0.5,
      "min_reproduce_energy": 30.0,
      "min_reproduce_age": 20,
      "default_offspring_energy": 100.0
    },
    "costs": {
      "move_cost": 1.6,
      "eat_cost": 0.05,
      "eat_reward_per_food": 5.0,
      "noop_cost": 0.4,
      "reproduce_cost": 0.1,
      "reproduce_attempt_cost": 1.0,
      "handling_cost": 0.05,
      "load_per_slot": 0.05
    }
  },
  "runtime": {
    "max_mesh_hops": 64,
    "max_vm_steps": 10000,
    "graph_node_base_cost": 0.00001,
    "vm": {
      "opcode_cost_multiplier": 0.000001
    }
  },
  "mutation": {
    "per_unit_rate": 0.005574712643678161,
    "body_per_unit_rate": 0.1,
    "phenotype": {
      "channel_step": 1,
      "channel_change_chance": 0.001,
      "polarity_flip_chance": 0.0002
    }
  }
}
```

Request rules:
- `seed` is required.
- Other domains are optional structured overrides.
- `world.terrain` and `world.world_seed` are accepted through the same partial
  config deep merge. Terrain is an ordered list of existing tagged
  `PatternParams` layers with optional/null bounds and seeds; the map seed is
  optional/null. GET config returns these effective fields and tick-zero
  projections contain their applied barriers before food/founders.
- Unspecified fields fall back to canonical defaults from world/runtime config
  specs.
- Startup/config keyspace is canonical from `v3-world-grid-spec.md` and
  `v3-runtime-config-spec.md`.
- Mutation tuning lives at top-level `mutation.*` in the startup/config keyspace
  (not under `runtime.*`). `mutation.per_unit_rate` and
  `mutation.body_per_unit_rate` are the mutation-count fields: each birth
  draws one trial per unit per chromosome, brain units at `per_unit_rate`,
  then body genes at `body_per_unit_rate` (T29.F02, T29.F04;
  [`v3-runtime-config-spec.md` Section 3](v3-runtime-config-spec.md#3-mutation-tuning-fields-canonical)), and the drift walk draws the same rule on the canonical founder's
  units. The keys of the retired per-birth rules (T11.F20, and the
  `chance` of `mutation.capacity` and `mutation.share`, T29.F02) are unknown
  fields and are rejected.
- `population.initial_creatures` and `population.founder_profile` are
  restart-only (Section 4.8).
- `population.founder_profile` is optional and selects the founder genome
  profile applied uniformly to every seeded founder. Wire values are the
  `snake_case` profile names tabulated in `v3-startup-seeding-spec.md`
  Section 5.1; absent means `v3_alpha1`. An unrecognized name is rejected with
  `422 validation_rejected`. The key is canonical in
  `v3-runtime-config-spec.md` Section 5.
- Unknown request fields are rejected.
- Invalid/non-viable startup requests are rejected with
  `422 validation_rejected`; no auto-normalization behavior is canonical.

Response:

```json
{
  "protocol_version": "v3alpha25",
  "state": "idle",
  "tick": 0,
  "config_digest": "sha256:<hex>",
  "seeded_creatures": 10000
}
```

`config_digest` computation:
- Serialize the effective config (after applying defaults and accepted
  overrides) as canonical JSON with keys sorted alphabetically at every nesting
  level, no whitespace.
- Compute SHA-256 of the resulting UTF-8 byte string.
- Format as `"sha256:<lowercase-hex>"`.

### 4.2 `POST /v3/simulation/start`

Response:

```json
{
  "protocol_version": "v3alpha25",
  "state": "running",
  "tick": 123
}
```

Rules:
- Idempotent when already `running`.

### 4.3 `POST /v3/simulation/pause`

Response:

```json
{
  "protocol_version": "v3alpha25",
  "state": "paused",
  "tick": 123
}
```

Rules:
- Idempotent when already `paused`.
- `idle` -> `pause` is invalid-state transition.

### 4.4 `POST /v3/simulation/step`

Request:

```json
{
  "steps": 1
}
```

Rules:
- Omitted `steps` defaults to `1`.
- Valid range: `1..=1000`.
- Endpoint allowed only in `paused` state.

Response:

```json
{
  "protocol_version": "v3alpha25",
  "state": "paused",
  "tick": 124,
  "steps_applied": 1
}
```

### 4.5 `GET /v3/simulation/status`

Response:

```json
{
  "protocol_version": "v3alpha25",
  "state": "running",
  "tick": 124,
  "population": 48,
  "mean_energy": 37.4,
  "last_tick_actions": {
    "move": 31,
    "eat": 12,
    "reproduce": 3,
    "noop": 2
  },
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
  },
  "last_tick_compute_total_mean": 18.7,
  "last_tick_compute_total_min": 0.0,
  "last_tick_compute_total_max": 52.0,
  "last_tick_compute_vm_mean": 8.1,
  "last_tick_compute_graph_mean": 10.6,
  "last_tick_food_occupancy_depletion_mean": 0.12,
  "last_tick_food_occupancy_depletion_occupied_cells": 3,
  "last_tick_food_growth_suppressed_by_occupancy_depletion": 0.7
}
```

### 4.6 `GET /v3/simulation/frame`

Response (full sparse frame):

```json
{
  "protocol_version": "v3alpha25",
  "state": "running",
  "tick": 124,
  "width": 1600,
  "height": 1600,
  "creatures": [
    {
      "id": 7,
      "x": 10,
      "y": 22,
      "energy": 41.0,
      "generation": 3,
      "phenotype_rgb": [204, 61, 61]
    }
  ],
  "food": [
    { "x": 5, "y": 9, "density": 0.42 }
  ],
  "barriers": [
    { "x": 12, "y": 8 }
  ]
}
```

Sparse-frame rules:
- `creatures` includes all live creatures.
- `food` includes only cells with non-zero food density.
- `barriers` includes only blocked cells.

### 4.7 `GET /v3/simulation/config`

With `?format=recipe`, returns just the complete current effective config as
JSON, without the protocol/state envelope or run seed. The app downloads the
response text directly so u64 seeds are preserved exactly. The default
response below remains unchanged. Save fetches current applied values rather
than pending form edits.

The app's Load Recipe action sends the original recipe JSON with its current
Run Seed through startup, using the same restart confirmation for running or
paused worlds. Recipes must be objects and exclude top-level `seed`. On success,
the app refreshes applied config/startup controls and tick-zero state without
reapplying the previous runtime config. Failures are visible; refresh failure
after a successful restart is identified separately. Large file seeds retain
u64 precision; ordinary numeric editing/restart requires safe integer seeds.

Response:

```json
{
  "protocol_version": "v3alpha25",
  "state": "paused",
  "config": {
    "population": {
      "initial_creatures": 10000,
      "max_creatures": 100000,
      "founder_profile": "v3_alpha1"
    },
    "world": {
      "width": 1600,
      "height": 1600,
      "edge_mode": "wrap",
      "food": {
        "shared": {
          "growth_rate": 0.09,
          "spread_threshold_ratio": 0.8,
          "spread_density_ratio": 0.25,
          "recovery_spawn_rate": 0.01,
          "recovery_floor_ratio": 0.01,
          "max_density": 1.0,
          "occupancy_depletion": {
            "enabled": true,
            "deposit_per_occupied_tick": 0.08
          },
          "grazing": {
            "enabled": true,
            "factor": 0.5,
            "floor": 0.05,
            "recovery_ticks": 1000
          }
        },
      "types": [
        {
          "name": "Primary Food",
          "color": "#22c55e",
          "initial_density": 1.0,
          "initial_coverage": 0.54,
          "growth_inhibitor": 0.2
        }
      ],
        "fertility": {
          "enabled": true,
          "min_fertility": 0.0,
          "max_fertility": 2.0,
          "layers": [
            {
              "algorithm": {
                "PoissonBlobs": {
                  "blob_count": 900,
                  "min_radius": 5.0,
                  "max_radius": 15.0,
                  "falloff": 0.5,
                  "seed": null
                }
              },
              "weight": 1.0,
              "target": "AllFoods"
            }
          ]
        }
      }
    },
    "energy": {
      "lifecycle": {
        "initial_energy": 20.0,
        "max_energy": 800.0,
        "energy_decay_per_tick": 0.5,
        "min_reproduce_energy": 30.0,
        "min_reproduce_age": 20,
        "default_offspring_energy": 100.0
      },
      "costs": {
        "move_cost": 1.6,
        "eat_cost": 0.05,
        "eat_reward_per_food": 5.0,
        "noop_cost": 0.4,
        "reproduce_cost": 0.1,
        "reproduce_attempt_cost": 1.0,
        "handling_cost": 0.05,
        "load_per_slot": 0.05
      }
    },
    "runtime": {
      "max_mesh_hops": 64,
      "max_vm_steps": 10000,
      "graph_node_base_cost": 0.00001,
      "vm": {
        "opcode_cost_multiplier": 0.000001
      }
    },
    "mutation": {
      "per_unit_rate": 0.005574712643678161,
      "body_per_unit_rate": 0.1,
      "phenotype": {
        "channel_step": 1,
        "channel_change_chance": 0.001,
        "polarity_flip_chance": 0.0002
      }
    }
  }
}
```

### 4.8 `PATCH /v3/simulation/config`

Request shape:
- Partial object with same structural domains as `GET /config` `config` payload.

Rules:
- Unknown fields rejected.
- `energy.costs.eat_reward_per_food` is live-editable and applies to types inheriting it (`energy_per_unit` absent/null). Food type `energy_per_unit`, `growth_rate`, `recovery_spawn_rate` overrides and `initial_fertility_only` are startup/restart-only fields; optional/null rates inherit their shared live values and explicit zero overrides.
- PATCH supports the full canonical keyspace from `GET /config`, including all
  top-level `mutation.*` keys owned by `v3-runtime-config-spec.md`, plus the
  runtime-editable `world.food.shared.occupancy_depletion.*` and
  `world.food.shared.grazing.*` keys cross-referenced by
  `v3-runtime-config-spec.md` and semantically owned by
  `v3-world-grid-spec.md`.
- PATCH uses deep merge: only specified keys are updated; unspecified keys
  retain their existing values at every nesting level.
- Invalid values rejected with `422 validation_rejected`; transport does not
  apply fallback/clamp normalization to invalid submitted values.
- A rejected patch applies nothing and names every offending path in
  `error.details.field_errors`.
- World topology fields (`world.width`, `world.height`, `world.edge_mode`,
  `world.terrain`, `world.world_seed`) are restart-only and rejected from PATCH
  by key presence, including null/empty values, atomically without state changes.
- Runtime and energy fields are editable in `idle` and `paused`.
- `population.initial_creatures` is restart-only and rejected from PATCH:
  founders are seeded only by `POST /v3/simulation/startup`, so a patched value
  would never take effect. `population.founder_profile` is restart-only and
  rejected from PATCH for the same reason: it is consumed once at startup
  seeding and never re-read afterward. `population.max_creatures` is a live
  reproduction cap and stays editable.
- `world.food.types[]` and `world.food.fertility.layers` are restart-only and
  rejected from PATCH.
- A startup request or PATCH naming a retired key (`energy.costs.failed_action_penalty`,
  the `startup` section, both retired by T16.F02) is rejected with
  `422 validation_rejected` as an unknown field naming the key; there is no
  alias or migration.
- Editing configuration in disallowed states returns
  `409 invalid_state_transition`.

Response:

```json
{
  "protocol_version": "v3alpha25",
  "state": "paused",
  "config": { "...": "effective config" }
}
```

### 4.9 `POST /v3/simulation/creature/:id/sample`

Request:

```json
{
  "ticks": 5,
  "include_perception_debug": false
}
```

Rules:
- endpoint is allowed only when simulation state is `running` or `paused`
- `ticks` defaults to `5`
- valid range for `ticks` is `1..=10`
- `include_perception_debug` is optional and defaults to `false`
- starting a new sample replaces any existing active sample
- when `include_perception_debug = true`, completed tick samples may include the
  optional `debug_perception` payload defined by the execution-sampler contract
  for each tick

Response:

```json
{
  "protocol_version": "v3alpha25",
  "status": "recording",
  "ticks_requested": 5,
  "include_perception_debug": false
}
```

### 4.10 `GET /v3/simulation/creature/:id/sample`

Recording response:

```json
{
  "protocol_version": "v3alpha25",
  "status": "recording",
  "ticks_completed": 2,
  "ticks_remaining": 3
}
```

Complete response:

```json
{
  "protocol_version": "v3alpha25",
  "status": "complete",
  "sample": {
    "creature_id": 7,
    "ticks": [
      {
        "tick_number": 124,
        "hops": [
          {
            "hop_index": 0,
            "route": {
              "kind": "vm_wrap",
              "raw_value": 2.5,
              "resolved_target_index": 2
            },
            "backend_trace": {
              "Vm": {
                "final_route_value": 2.5
              }
            }
          }
        ],
        "static_inputs": { "...": "existing local snapshot" },
        "debug_perception": null
      }
    ]
  }
}
```

Execution-sampler rules:
- when the request did not ask for perception debugging,
  `debug_perception` is `null`
- when the request asked for perception debugging, `debug_perception` contains
  the extended-perception snapshot for that tick: `area_food`, `area_barrier`
  and `area_occupancy` (7 each) and `nearby` (72, the `NearbyCreature`
  layout of sensor spec Section 5.4)
- sampler route payload is `route { kind, raw_value, resolved_target_index }`
- VM trace route scalar field is `final_route_value`
- Graph trace payload includes effect-phase structural records:
  - `output_sinks[]` entries with `wired`, `weighted_inputs` (each edge's
    value times its applied weight, in sink order; T25.F06), `weighted_sum`,
    `applied`, `applied_value`
- each tick carries `passes[]`, one record per pass (T19.F04): `pass_index`,
  `end_reason` (`Decided`, `PassCapReached`, `NoTargets`, `MissingNode`,
  `EnergyExhausted`), `votes` (57 floats in `VoteSink` catalog order, the
  pass's final vote vector), `best` (each kind's chosen sink in kind order
  `Eat`, `Move`, `Reproduce`, `StealEnergy`, `GiveEnergy`, `PickUp`, `Place`, a `VoteSink` such as `"Eat"` or
  `{"Directed":["Move",3]}`; the heading tie's choice for a directed kind), `bars` (seven
  integers, the bars the pass started with), `effective_votes` (seven floats,
  kind order, `drive + best − bar` for a directed kind), `committed` (the action the pass committed, or `null`), and
  `hops`
- each tick carries `heading`, the direction string (`"N"` to `"NW"`) the
  tick started with (T11.F30)
- each tick carries `termination_reason` (`NoDecision`, `TerminateVoted`,
  `ActionCapReached`, `EnergyExhausted`) and `commit_counts`, the final
  per-kind bars (commits of each kind this tick)
- each tick carries `signal_writes`, eight entries by channel: the tick's
  committed signal write, `null` where nothing wrote (T27.F02)
- each hop carries `pass_index` beside the tick-wide `hop_index`, and
  `vote_contribution`, the 57 floats that hop committed; zeros when the
  dispatch ended exhausted and committed nothing
- each hop carries `decision_inputs` (T19.F06), the decision-state values
  the dispatch's inputs resolved against, each as the input read returns
  it: `action_votes` (57, `ActionVotes`), `previous_pass_votes` (57,
  `PreviousPassVotes`), `commit_counts` (7 floats, `CommitCounts`), and
  `hops_this_tick` (`HopsThisTick`); they are what the node could read, not
  proof of a read
- `static_inputs.carried` holds the four carry slot codes the `CarriedSlot`
  inputs read (0 empty, 1 food; T28.F01)
- `static_inputs.previous_outcome` holds the four scaled `PreviousOutcome`
  channels the genome reads (`EnergyDelta`, `ActionSuccess`, `DamageDelta`,
  `OffspringSuccess`)
- `static_inputs.signals` holds the eight held signals the `OwnSignals`
  input reads, by channel (T27.F04)
- a hop's `route` is recorded exactly when the pass loop applies one: `null`
  on a dispatch that ended exhausted or decided its pass; kept on a route
  toward a missing node and on the route taken just before the per-pass cap.
  A hop the per-tick ramp cannot afford counts in its pass's `hops` but is
  not recorded
- the Graph trace carries `max_delta` per evaluation and no convergence
  fields
- the VM trace has no metadata buffer (`final_meta` was removed)
- sampler wire DTO ownership and mapping live in `v3-server/src/transport/`
  (`sample_protocol.rs`, `sample_assembler.rs`)
- detailed perception field ownership remains in `v3-sensor-spec.md`

### 4.11 `GET /v3/simulation/creature/:id`

Path parameters:
- `:id` — creature FFI ID (u64).

Query parameters (all optional):
- `since_tick` (u64) — when present, only action_log entries with
  `entry.tick > since_tick` are returned. Omit for the full log.
- `exclude` (string) — comma-separated field names to omit from the response.
  Valid values: `brain`, `learning`, `action_log`, `shared_memory`,
  `signals`, `diagnostics`. Excluded fields are absent from the JSON (not set to null).
  Unknown names are silently ignored.

Response (full, no query parameters):

```json
{
  "protocol_version": "v3alpha25",
  "id": 7,
  "position": { "x": 10, "y": 22 },
  "energy": 41.0,
  "max_energy": 200.0,
  "steal_share": 0.2,
  "give_share": 0.2,
  "age": 84,
  "generation": 3,
  "heading": "NE",
  "complexity": 12,
  "phenotype": {
    "channels": [128, 0, 64, 0, 0, 0],
    "active_channel": 0,
    "polarity": [true, false, true, false, false, false],
    "rgb": [128, 0, 64]
  },
  "latest_tick": 84,
  "brain": { "entry_node_id": 0, "nodes": ["..."] },
  "shared_memory": [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
  "signals": [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
  "action_log": [
    {
      "tick": 84,
      "action_type": "Eat",
      "result": "Success",
      "direction": 255,
      "energy_before": 35.5,
      "energy_after": 41.0,
      "amount": 6.0,
      "material": { "kind": "food", "food_type": 0 },
      "priority_bid": 0.5
    }
  ]
}
```

Field definitions:

| Field | Type | Description |
|-------|------|-------------|
| `protocol_version` | string | Always `"v3alpha25"`. |
| `id` | u64 | Creature FFI ID. |
| `position` | `{x, y}` | Current grid position. |
| `energy` | f32 | Current energy level. |
| `max_energy` | f32 | The creature's own energy capacity (the body gene `capacity`, T26.F02, T29.F02): the cap its credits are clamped at, in `[energy.capacity.min, energy.lifecycle.max_energy]`. |
| `steal_share`, `give_share` | f32 | The body's stored heritable exchange shares (T27.F03), in the `[exchange.share_min, 1]` in force at the creature's birth: the share of a victim's store a steal at effort modifier 1 takes, and of its own store a gift passes. |
| `age` | u64 | Ticks alive. |
| `generation` | u64 | Reproduction generation (0 = founder). |
| `heading` | string | Direction of the creature's last committed `Move` (`"N"` to `"NW"`); at birth the step from its parent, at seeding a drawn direction (T11.F30). |
| `carried` | array | The four carry slots in slot order (T28.F01): `null` for an empty slot, `{kind: "food", food_type, amount}` for a carried bite of food in density units, or `{kind: "barrier"}` for a carried barrier (T28.F02). |
| `complexity` | u32 | Genome complexity (node count). |
| `phenotype` | object | Visual phenotype state. |
| `latest_tick` | u64 | Tick of the most recent action_log entry (0 if empty). Always present, even when `action_log` is excluded. Used as cursor for `since_tick`. |
| `brain` | object | The brain as the simulation applies it (T30.F01; omitted when `exclude` contains `brain`): `entry_node_id` and per node its `annotation` (reachability, read and write classes, liveness), flat `input_refs`, `backend` and route `targets`. A Graph backend lists `compute_nodes` and `output_sinks`, each `{kind, edges}`; an edge carries `source`, `own`, `genomic` (the composed weight), `applied` (the weight in force) and, for a member, `member: {bundle, policy, credits, site?, field?, pattern, scale}` (`policy` `inherit`, `static` or `own`, T25.F12) and, for an edge learner, `learner: {rule, learning_rate, weight_clamp, lamarckian, modulation?, retention, source, initialized, learned?, trace?}` (the learner's effective learning, one wire `Learning`, and `source` `lone`, `own` or `member_default`); its `bundles` list `{source, wiring, scale, scale_learning?, member_default?, learned_scale?, coordinates: [{field, site, member?}]}`, each slot a wire `Learning` and each coordinate's `member` the `{surface, container, edge}` location of the member sitting there (omitted for a hole, T30.F14). The wire `Scope` and `LearnerScope` are gone (`PROTOCOL_VERSION` `v3alpha18`, T25.F12). A VM backend carries `register_count`, `constants`, `program` and `signal_channels`, the held channel each `WriteSignal` writes by program index (`VmInstruction::signal_channel`, T27.F02; omitted for a program without one). Every number is read from a genome or runtime read API. |
| `learning` | array | Per Graph node with a dynamic edge: `{node_id, edges: [{surface: "compute" \| "sink", container, edge, applied, learned?, trace?, initialized?}], scales: [{group, learned?, initialized}]}`, every learner and passive member in canonical edge order, a learner adding `initialized` and, once initialized, `learned` and `trace`. Built by one merge-walk; computed on every request; omitted when no node carries a dynamic edge or `exclude` contains `learning`. |
| `shared_memory` | `f32[]` | 16-slot creature shared memory (omitted when `exclude` contains `shared_memory`). |
| `signals` | `f32[]` | The eight held signal values by channel (T27.F02; omitted when `exclude` contains `signals`). |
| `action_log` | array | Action log entries (omitted when `exclude` contains `action_log`). |

`ActionLogEntry` field definitions:

| Field | Type | Description |
|-------|------|-------------|
| `tick` | u64 | Simulation tick when the action was executed. |
| `action_type` | string | One of `NoOp`, `Eat`, `Move`, `Reproduce`, `StealEnergy`, `GiveEnergy`, `PickUp`, `Place`. |
| `result` | string | One of `Success`, `NoFood`, `Blocked`, `InvalidTarget`, `AgeConstraints`, `EnergyConstraints`, `PopulationCap`, `TransferredAndKilled`, `NoVictim`, `NoRecipient`. A steal with no victim or nothing to take is `NoVictim`; a give with no recipient is `NoRecipient` and one with nothing to give `EnergyConstraints`. A pick-up or place ends in `Success`, `Blocked` (an off-world or barrier target), `SlotOccupied`, `NoFood`, `SlotEmpty` or `NoRoom` (T28.F01). |
| `direction` | u8 | Direction parameter (0-7 cardinal+diagonal, 255 = N/A). |
| `energy_before` | f32 | Creature energy before the action. |
| `energy_after` | f32 | Creature energy after the action (includes costs). |
| `amount` | f32 | Action-specific amount (food consumed, energy stolen, energy given, transfer fraction in [0, 1] for Reproduce, the food a pick-up took or a place set down, 1 for a barrier dug or built, 0 otherwise). |
| `material` | object or null | What the action moved (T28.F02): `{kind: "food", food_type}` for an Eat's selected type or a successful pick-up's or place's food, `{kind: "barrier"}` for a barrier dug or built; `null` otherwise. |
| `priority_bid` | f32 | Priority bid value for that tick. |

`phenotype` sub-object:

| Field | Type | Description |
|-------|------|-------------|
| `channels` | `u8[6]` | Per-channel phenotype values (2 per RGB component). |
| `active_channel` | usize | Index of the currently mutating channel. |
| `polarity` | `bool[6]` | Per-channel drift direction (true = incrementing). |
| `rgb` | `u8[3]` | Derived RGB color. |

Incremental polling pattern:
1. First request: `GET /v3/simulation/creature/:id` (no query params) — full response.
2. Subsequent requests: `GET /v3/simulation/creature/:id?since_tick={latest_tick}&exclude=brain` — returns only new action_log entries and omits the brain, which the client keeps from the first request; `learning` is returned on every poll because the weights in force move, and the client replaces its copy and joins it to the brain by `(surface, container, edge)`.
3. Client appends returned action_log entries to its local cache, trimming to ring buffer capacity.

Error cases:
- `404 not_found` — creature ID does not exist.

---

## 5. WebSocket Stream Contract (`/v3/ws`)

Event envelope:

```json
{
  "protocol_version": "v3alpha25",
  "event": "status",
  "tick": 124,
  "payload": {}
}
```

Allowed events:
- `status`
- `frame`
- `health`
- `world_static`: the full static payload (dimensions, barrier mask, food
  types, fertility), sent by the subscribe priming and on a full static
  change.
- `world_barrier_diff` (T28.F03): `{projection_revision,
  from_world_static_revision, world_static_revision, tick, added, removed}`
  for a barrier-only static change (a creature's dig, build or death drop, a
  barrier stroke or a pattern apply): the cells, as ascending indices
  `y * width + x`, set (`added`) and cleared (`removed`) since the mask the
  session was last sent at `from_world_static_revision`. A client whose
  barrier state is at `from_world_static_revision` applies it; one past
  `world_static_revision` ignores it; any other has a gap and re-sends its
  `subscribe_view`, whose priming sends a full `world_static`.
- `world_barriers` (T28.F02): `{world_static_revision, barrier_mask}`, the
  full mask, for a barrier-only change whose diff would encode larger than
  the mask. A session whose last full `world_static` is behind the last
  non-barrier change gets a full `world_static` instead of either
  (`v3-server-query-projection-spec.md` Section 5). The client replaces only
  its mask and revision.

Payload mapping:
- `status` payload is the compact status payload (`state`, `population`,
  `mean_energy`, `last_tick_actions`, reproduction totals, last-tick compute
  summaries, and last-tick food occupancy depletion summaries).
- `frame` payload is the compact frame payload (`width`, `height`, `creatures`,
  `food`, `barriers`).
- `health` payload mirrors the same last-tick food occupancy depletion
  summaries alongside the cumulative health counters:

```json
{
  "population": 48,
  "mean_energy": 37.4,
  "last_tick_food_occupancy_depletion_mean": 0.12,
  "last_tick_food_occupancy_depletion_occupied_cells": 3,
  "last_tick_food_growth_suppressed_by_occupancy_depletion": 0.7,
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
  },
  "reproduction_actions_attempted_total": 721,
  "reproduction_actions_spawned_total": 129,
  "reproduction_actions_rejected_total": 592,
  "reproduction_actions_rejected_total_by_reason": {
    "RejectedInvalidTarget": 512,
    "RejectedAgeConstraints": 30,
    "RejectedEnergyConstraints": 50
  },
  "mutation_events_skipped_total_by_reason": {
    "ParseabilityViolation": 58,
    "NoApplicableTarget": 130
  },
  "genome_complexity_mean": 21.4,
  "genome_complexity_min": 3,
  "genome_complexity_max": 91,
  "deaths_total": 81,
  "deaths_total_by_cause": { "lifecycle_decay": 30, "action_move": 51 },
  "food_total_density_by_type": [412.5, 88.0],
  "generation_mean": 3.4,
  "generation_max": 9,
  "genome_size_mean": 101.2,
  "lineages_alive": 17,
  "lineages_effective": 11.3,
  "world_inputs_read_mean": 4.6,
  "plasticity_changes_total": 20311,
  "shared_memory_writes_changed_total": 812,
  "creature_ticks_total": 96000
}
```

Census fields in `health`:
- `deaths_total` and `deaths_total_by_cause` are cumulative; cause keys are
  `DeathCause` keys and only causes with at least one death appear.
- `food_total_density_by_type` is the summed density per ordinary food type
  after the last tick, indexed by food type.
- `generation_*`, `genome_size_mean`, `lineages_*` and
  `world_inputs_read_mean` describe living creatures at the frame tick.
  `lineages_effective` is `exp` of the Shannon entropy over founder lineages.
- `plasticity_changes_total`, `shared_memory_writes_changed_total` and
  `creature_ticks_total` are cumulative work counters; divide deltas by the
  `creature_ticks_total` delta for a per-creature-tick rate.

Mutation map-key rules:
- Domain map keys use stable domain strings (`Topology`, `Vm`, `Graph`,
  `InputRef`).
- Operator map keys use stable `Domain.Operator` strings (for example
  `Topology.AddNode`, `Vm.VmInstructionMutation`).

Envelope/payload consistency rules:
- Envelope `tick` is canonical for each event.
- `status` and `frame` payloads must not duplicate envelope-owned keys
  (`protocol_version`, `tick`).
- Any duplicated envelope-owned keys inside payload are protocol-invalid.

Emission frequency:
- Events are emitted once per completed tick while the simulation is `running`.
- Implementations may throttle emission (for example emit every Nth tick) for
  performance, but must document the throttle policy. The default v3alpha25
  behavior is per-tick emission.

Ordering rules:
1. `tick` is monotonic non-decreasing per connection.
2. For the same tick, emission order is `status -> frame -> health` when all are
   emitted.
3. Event/payload mismatches are protocol-invalid.

---

## 6. Error Envelope (Normative)

All non-2xx HTTP responses use:

```json
{
  "protocol_version": "v3alpha25",
  "error": {
    "code": "validation_rejected",
    "message": "startup request failed validation",
    "details": {
      "endpoint": "/v3/simulation/startup",
      "field_errors": [
        { "field": "population.initial_creatures", "reason": "must be >= 1" }
      ],
      "expected_state": "paused",
      "current_state": "running"
    }
  }
}
```

Required error codes:
- `invalid_request` (`400`)
- `invalid_state_transition` (`409`)
- `validation_rejected` (`422`)
- `internal_error` (`500`)

`details` fields are optional and context-specific.

---

## 7. Out-of-Scope API Surfaces (v3alpha25)

Not part of this version:
- `GET /v3/simulation/snapshot`
- `POST /v3/simulation/snapshot`

Snapshot import/export contracts require a follow-up spec.

---

## 8. Cross-Spec Ownership Map

- Startup seeding and founder baseline policy:
  `v3-startup-seeding-spec.md`
- World defaults and spatial validity behavior: `v3-world-grid-spec.md`
- Runtime/energy/mutation key defaults: `v3-runtime-config-spec.md`
- Extended-perception field layout and formulas: `v3-sensor-spec.md`
- Phenotype state model and mutation algorithm: `v3-phenotype-spec.md`
- Tick action ordering/arbitration: `v3-tick-orchestration-spec.md`
- Required observability semantics: `v3-evolution-observability-spec.md`
- Local runner NDJSON output contract: `v3-cli-contract-spec.md`

This file remains canonical for v3alpha25 server transport/API semantics.

---

## 9. Policy References

- Runtime truthfulness invariant is canonical in
  `docs/strategy/architecture.md` (`Runtime Truthfulness Invariant`).
- Determinism scope is canonical in root `AGENTS.md`.
