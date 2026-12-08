# T30.F19 — The Config Panel Reads Core Defaults

**Status**: Complete
**Last updated**: 2026-11-01
**Feature**: T30.F19
**Track**: [T30 — Core Boundaries](../../roadmaps/t30-core-boundaries.md)

## Goal

Resetting any config-panel field sets it to the simulation's own default,
and the founder-size text in the panel's tooltips shows the core's founder
unit counts. Both come from a read-only projection the server owns and
serves, with generated frontend types. The frontend keeps no hand-copied
config default and no founder count. Simulation behavior is unchanged.

## Non-Goals

- No `v3-core` change: no config field, default, normalization or
  validation rule, founder anchor (`FOUNDER_GENOME_SIZE_UNITS`) or
  `default_per_unit_rate` changes.
- The panel's field bounds, slider spans and steps stay the panel's.
- The panel keeps its own starting values where the core defines no
  default: the `Fbm`, `Channels` and `Uniform` algorithm parameters
  (`FertilitySection.tsx` `defaultAlgorithm`), `DEFAULT_PATTERN_PARAMS`,
  and the label and palette colour of an added food type.
- The projection does not change while a server runs, so the frontend does
  not refresh it.

## Inputs and Invariants

Inputs: the T30 row and its Notes entry for F19 (user, 2026-10-29: "Add a
roadmap row for a server-owned default-config projection the panel reads,
and key the markers to it."), debt G29, T29.F03's audit row M2, and the
code on `f7e1757dc`. The
[readings](../../progress/readings/t30-f19.md) hold the inventory of every
copied default, the options considered and the preparatory audit (A1–A9).

Invariants:

1. **One projection, values from their owners.** `GET
   /v3/simulation/defaults` returns a server wire type with these members:
   - `config`: the server's `startup_defaults`, the config a startup
     request is resolved over (`http/lifecycle.rs:76`). In production this
     is `SimulationConfig::default()` normalized (`app_state.rs:27-30`).
   - `food_type`: `FoodTypeConfig::default()`.
   - `fertility_layer`: `FertilityLayer::default()`.
   - `fertility_blend`: `FertilityBlend::default()`.
   - `founder`: the canonical founder's unit counts, read from
     `creature::founder::v3alpha1_founder_genome()`. Brain units come from
     `brain_units()`, body units from `BodyGenome::UNITS`, and the total
     from `genome_size()`. Core pins this total to
     `FOUNDER_GENOME_SIZE_UNITS`.

   The server only selects these values. It calculates none of them and
   holds no copy. The handler does not take the simulation lock.
2. **Generated types.** The response type and the founder-count type are
   roots of `render_roots` (`v3-server/src/wire_types.rs`). Their
   TypeScript files are committed under `frontend/src/types/generated/`.
   No frontend file declares any part of them by hand.
3. **Every reset reads the projection.** `defaultValue` is removed from
   `FieldDef`, `EnumFieldDef` and `BooleanFieldDef`.
   - A live row's default is the projection config's value at the row's
     path.
   - A restart row's default is the projection config's value at the
     config path that `baselineValueAt` (`shared/baseline.ts`) maps the
     preset path to.
   - A food-type card row's default is the matching `food_type` field.
   - A row whose path has no projection value shows no reset control.
   - The `?? field.defaultValue ?? 0` value fallbacks
     (`FertilitySection.tsx:443-444, 748-749`) are deleted: the preset is a
     complete served config, so every row has a value.
4. **Founder text reads the projection.** The `per_unit_rate`, replication
   and gestation tooltips (`MutationSection.tsx`,
   `EnergyLifecycleSection.tsx`) are rendered from `founder`. The config
   search matches the rendered text. No frontend production file contains
   a founder count, size or brain/body split as a literal. The
   `per_unit_rate` tooltip names the founder's counts and drops "expect
   about 0.49 events", because that figure is the mutation supply computed
   in the frontend. Both `WORKAROUND(T30.F19)` markers are deleted.
5. **The startup store holds no default.**
   - `createFoodType`, `defaultFoodShared`, `defaultPoissonLayer`,
     `buildDefaultFoodConfig` and `buildDefaultPreset` are deleted.
   - The preset is absent until the live config hydrates it, and
     `fromServerConfig` is its only constructor.
   - An added food type is `food_type` with the panel's label and colour.
   - An added fertility layer, and choosing `PoissonBlobs` as a layer's
     algorithm, start from `fertility_layer`.
   - An absent blend reads as `fertility_blend`. The request sends each
     layer's blend as the store holds it.
   - The store's copy of `normalize_food_types` (A4) is deleted: the empty
     catalog fill, the shared-field fill, the non-finite fallbacks and the
     range clamps. Hydration takes the served config as it is. `FieldRow`
     clamps committed edits to the field bounds, and `resolve_config`
     (`config/recipe.rs:80`) normalizes the startup request. Layer
     retargeting on food-type removal stays.
   - The field-by-field food adapters between identical generated types
     (A9: `fromServerFoodConfig`, `buildStartupFoodRequest`) are deleted.
     Hydration clones the served food config whole, and the request sends
     the preset's food config as held.
   - The A5 and A7 fallbacks are deleted, and `FoodTypeCard`'s shared-value
     props become required.
6. **The panel waits for both sources.** The frontend fetches the
   projection when it fetches the config at startup. It fetches it again
   whenever it fetches the config and holds no projection. Each tab
   renders its fields only once the live config and the projection have
   both arrived. Until then it shows a loading state, with no field and no
   placeholder value (`frontend/AGENTS.md`: never fabricate runtime state).
   Every successful WebSocket connection fetches whichever of the two is
   still missing, and after a failed fetch the loading state offers a
   Retry that fetches it, so a failed fetch never strands the panel.
   Restart (`ControlBar.tsx`) and recipe load (`RecipeControls.tsx`) are
   unavailable while no preset is held.
7. **No behavior change.**
   - The diff touches no `crates/v3-core` file.
   - For every value the panel's controls can produce, a startup or
     `PATCH` request resolves to the same config as before.
   - Reset values change only where a deleted copy differed from the core
     default. The readings list those fields.

## Architecture

The projection reads defaults from their owners:

- `config`: `SimulationConfig::default()` and `normalize`, plus the
  `Default` impls of `FoodTypeConfig`, `FertilityLayer` and
  `FertilityBlend`.
- genome: `brain_units`, `genome_size` and `BodyGenome::UNITS`.
- `creature`: `founder::v3alpha1_founder_genome` and the anchor it pins.

`docs/architecture.md` section 2 allows the config schema on the wire. It
also makes `v3-server` the owner of query projections and its own wire
types, and the frontend a renderer whose types are generated from the
server's.

The feature pays G29. Closure deletes the G29 line from section 5.

The shared rule this feature changes is where a frontend default comes
from. It moves from literals in `config-panel/*` and
`stores/startupConfig.ts` to the owners' resolved values, which the server
serializes and calculates nothing from. The frontend's copy of config
normalization (A4) is removed in favour of the owner's
`normalize_food_types`, which `resolve_config` already applies to every
startup request.

The plan commit edits section 2's frontend row to name what this row
enforces: the frontend never copies a config default or a core constant by
hand. No other boundary moves.

## Telemetry

Not applicable: the feature changes nothing a run does. It adds a
read-only HTTP route and frontend reads, and no signal derives from them.

## Verification Plan

**Question.** Does every panel reset value and founder-size text come from
the server's projection, with the simulation unchanged? Any of these
readings would show it wrong:

- In the frontend tests, a reset or founder text that does not follow a
  mock projection whose values differ from the mock config and from the
  deleted literals.
- In the server test, a projection value that differs from its core
  owner's value.
- Any diff under `crates/v3-core`.

| Check | Declared | Reason |
| --- | --- | --- |
| Benchmark profiles | `none` | Only server transport and the frontend change, and no `v3-core` file is touched, so no trajectory or cost can move (the workflow table's frontend row; the track's verification note). |
| Slow tests (`make rust-test-slow`) | `not run` | No `crates/v3-lab` change. |

## Implementation Tasks

- [x] Server: add the route and its wire types (invariants 1–2). Add both
      types to `render_roots` and regenerate the TypeScript files
      (`PETRI_WRITE_TS_TYPES=1 cargo test -p v3-server generated_types`,
      then `npm run lint:fix`). In `crates/v3-server/tests/server.rs`, use
      a non-default `AppState::from_config` baseline to test that `config`
      is that baseline normalized. Test that the element defaults equal
      their `Default` impls and that `founder` equals the canonical
      founder's read APIs.
- [x] Frontend transport: add the API call and a store for the
      projection, with the fetches, the reconnect retry, the loading state
      and the preset guards of invariant 6.
- [x] A1: remove `defaultValue` from the field types and every section.
      `FieldRow`, `EnumRow` and `ToggleRow` read their default from the
      projection (invariant 3).
- [x] A2: render the three founder-size tooltips from `founder`, and
      delete both `WORKAROUND(T30.F19)` markers (invariant 4).
- [x] A3, A5, A6, A7, A9: apply invariant 5 to `stores/startupConfig.ts`,
      `FoodTypeCard.tsx` and `FertilitySection.tsx`.
- [x] A4: delete the store's food normalization copy, and rewrite its tests
      against the served config.
- [x] A8: `MOCK_CONFIG`'s comment calls it test data. Add a mock
      projection fixture whose values differ from `MOCK_CONFIG` and from
      the deleted literals.
- [x] Tests, using the mock projection:
  - a live, restart and food-type card reset sets the projection's value;
  - the founder tooltips show its counts, and the search finds them;
  - an added food type or layer starts from its element default;
  - no field renders before both sources arrive, and a reconnect or the
    Retry action fetches a missing one (Retry with no reconnect).

  The request-building tests in `startupConfig.test.ts` keep their
  expected requests for every input the panel's controls can produce
  (invariant 7); only the assertions on the store's own normalization go.
  Delete the tests that pin copied defaults (`EnergyCostsSection.test.ts`,
  `RuntimeSection.test.ts` default assertions, and `groups.test.ts:55-72`).
- [x] Readings: list every field whose reset value changed. Compare the
      deleted literals with the projection the server test serves.

## Verification

Commands and results are in the
[readings](../../progress/readings/t30-f19.md#verification-results).

- [x] Server: `cargo test -p v3-server` passes, including
      `defaults_serve_the_normalized_baseline_element_defaults_and_founder_counts`
      and `generated_types_match_the_wire_types`; `cargo check`, `cargo fmt`
      and `make rust-clippy` exit 0.
- [x] Frontend: `npm run lint`, `npx vitest run` and `npm run build` in
      `frontend/` pass.
- [x] No copy remains: no `defaultValue` and no `WORKAROUND(T30.F19)` in
      `frontend/src`; the readings list no reset value change.
- [x] No `crates/v3-core` file differs from `main`.
- [x] `make check` -> exit 0 at tested commit e139b9875 (the feature
      rebased onto T30.F11's closure without conflicts).
- [x] Benchmark summaries: `Not run: Verification Plan`.

## Performance and Goal Impact

**Predeclaration.** This is not a mechanism feature. It adds no compute to
a run, and no indicator can move: the simulation code is unchanged.

**Measured verdict.** Not run: Verification Plan.

## Success Criteria

- [x] Every config-panel reset sets the value the server's projection
      gives for that field.
- [x] Every founder-size text shows the projection's counts.
- [x] No frontend production file holds a copied config default or a
      founder count.
- [x] G29 is deleted from `docs/architecture.md`.
- [x] The simulation is unchanged.

## Notes for AI Agents

- Decision: audit rows A1–A9 in the readings are in-feature. A1–A3 are the
  row's own scope (G29). A4–A9 remove duplicates on the feature's path.
- Decision: the final review's one finding, a code-health P3 (the
  `hydrated` and `touched` store flags duplicated the nullable preset), was
  fixed in e139b9875; the design lens's `architecture:` line is paid by
  deleting G29.
- Deferred: the startup store test "does not overwrite user edits after
  touch" still names the removed `touched` flag; rename it when the store
  is next touched.
- Cost: `/usage` totals not collected (a user command); implementer passes
  3 (advisor consults 2, 1, 1); spec-owner resumes after Plan 0; Codex
  challenge rounds 3, final verdict `ready`; final review findings:
  correctness 0, design 0, code health 1 P3.
