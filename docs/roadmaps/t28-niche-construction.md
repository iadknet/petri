# T28 — Niche Construction

**Status**: In Progress
**Last updated**: 2026-11-03
**Master**: [Program Roadmap](../roadmap.md)

## Goal

Creatures carry food and barriers in four slots, set them down elsewhere and
pay to haul them, so the world they leave behind is partly one they built.
Design, options and user decisions:
[interaction features design note](../strategy/interaction-features-design-2026-10-20.md);
reviews: [T26–T28 design review](../progress/readings/t26-t28-design-review.md),
[T28 design review](../progress/readings/t28-design-review.md) (against `docs/architecture.md`).

## Track Success Criteria

- [x] A creature has four slots, picks up into and places from a named slot in a chosen direction, senses each slot's content, and pays a movement surcharge per occupied slot.
- [x] Food can be picked up, carried and placed, and barriers dug out and built; transfers conserve material, and every loss (overflow, failed death drop, food under a built barrier) is a recorded sink, separate from growth and consumption.
- [x] Both run in all three goal worlds, and the goal readings report pick-ups, placements, Canyon's remaining wall count, and the final barrier mask's largest connected open component and disconnected occupied regions, including zero.
- [ ] A barrier edit, by a creature or the paint tool, reaches each subscribed client as the cells it changed, and the client patches its mask and barrier layer in place; a client that is behind gets the full mask or full static payload.

## Executable Features

- [x] **T28.F01 — Carrying and Food Caching** — Depends on: T26.F02, T27.F03, T29.F03, T30.F05, T30.F09, T30.F17, T30.F19, T30.F20
  - Goal: Caching and seed dispersal: a creature picks food into one of four slots, carries it at a cost and sets it down elsewhere, where it can be eaten later or grow.
- [x] **T28.F02 — Digging and Building** — Depends on: T28.F01
  - Goal: Burrows and walls: a creature digs a barrier out of the ground into a slot and builds it elsewhere, so walls outlast their makers and shape who comes after.
- [ ] **T28.F03 — Barrier Change Diffs** — Depends on: T28.F02
  - Goal: A dig, build or paint stroke reaches clients as the cells that changed and is patched into the client's mask and cached barrier layer in place, so a one-cell edit no longer resends the whole mask (about 320 KB at 1600²) or redraws every wall.

## Notes for AI Agents

- Simulation mechanics owns pick-up, placement, digging, building and death
  drops as transactions: the material move is atomic and settles once, its
  stock, transfer and sink records stay apart from energy, and the
  attempt's effort is charged either way.
- User decisions (2026-10-20): four slots with a slot-index parameter per
  action (`PickUpSlot`, `PlaceSlot`, rounded to 0..3) and per-slot self
  inputs reading 0 empty, 1 food, 2 barrier; directions use the drive plus
  eight direction sinks; every barrier is movable, nothing decays, and
  Canyon's wall drift is a reported finding, not a blocker. The research
  objections to index parameters and ordinal codes are recorded in the
  design note §3 E; the specs report per-slot use.
- F01 lands `WorldState::place_barrier/remove_barrier`, which hold the
  paint tool's rules except that a creature's placement rejects an occupied
  cell rather than evicting. Creature-moved barriers reach clients through
  the existing projection publication, which already compares the barrier
  mask (`crates/v3-server/src/query/projection.rs`), with no second
  revision counter (review finding 3). F02, the first row whose creatures
  move barriers, adds the creature-edit → publication → client-update
  fixture (T28 design review 2026-11-02, F1); F01 verifies the extracted
  helpers on their own. F01 extends T27.F01's input-bucket table with its
  slot inputs.
- Carried food cannot be eaten from a slot. It is placed on the ground and
  eaten there (user ruling, 2026-10-20, review round 5 finding 6).
- F01 owns the live food contract; the archived T06.F01 contract covers
  barriers only:
  - pick-up takes one bite of food (the spec justifies a densest-type rule
    as body mechanics or lets the type be chosen) as
    `(type, amount)` within the configured density bounds;
  - placement into a partly full cell either keeps the remainder in the slot
    or rejects atomically (the spec chooses);
  - food death-drop validity, and exactly-once biological drops distinct
    from administrative removal (paint eviction), which discards;
  - carried stock, overflow and destruction as named ledger buckets;
  - successful and failed handling charges, and the load surcharge through
    the mechanics' action cost law (T30.F06 moves move-effort composition
    there from T26.F01's `CreatureState::move_effort`; archived start 0.05
    per slot);
  - inspection, frontend types and trace surfaces for slots;
  - carried food when a runtime config patch lowers a type's `max_density`
    (which already clamps ground stock): the spec keeps it, rejects the
    patch, or records the reduction in a named bucket, through the food
    owner's existing reconfiguration route (T28 design review 2026-11-02,
    F3).
  Open for the spec: placed food against grazing and fertility state.
- F02 owns food displaced or destroyed by a built barrier (growth zeroes
  food on barrier cells) and barrier death drops per the archived T06.F01
  contract. It adds no sinks or parameters; its expected pin changes come
  from applied barrier behavior.
- F01 depends on T26.F02 because both change the move-effort function, and
  on T27.F03 because both add directed kinds to the same catalog; it
  depends on T29.F03, T30.F05 and T30.F09 so every architecture debt is
  paid before carrying lands (user, 2026-10-27; T30.F09 added the same day:
  "Add T30.F09 as a dependency of T27.F02 and T28.F01, like T29.F03 and
  T30.F05"), and on T30.F20 (user, 2026-11-02, answering F01's round-1
  step-back on the input vocabulary: "Add a new row that repairs the input
  vocabulary and make T28.F01 depend on it. It gets a track-design review
  and is committed on main, then this run stops. F01 resumes after the
  repair lands."), so its four slot inputs land as one declaration; F02
  inherits all of that through F01.
- Both are creature-authored pressures under the
  [shared baseline contract](../workflow.md#environmental-pressures-in-the-standard-baseline).
- Verification: F01 viability first, gate + goal; F02 viability first,
  gate + goal (goal-long dropped by the user, 2026-11-03). Each spec
  predeclares its expected changes by artifact.
- F03 (user, 2026-11-03). Asked "Are we passing a diff to the frontend of
  what changed, so it doesn't have to redraw the whole map?", the assistant
  traced T28.F02's path: `world_barriers` carries the full barrier mask
  (`crates/v3-server/src/transport/protocol.rs`), the frontend re-decodes
  it (`frontend/src/adapters/worldFrame.ts`) and rebuilds the whole cached
  barrier layer (`frontend/src/canvas/renderer.ts` `ensureBarrierLayer`).
  The user answered "Yes, let's draft that as a feature". Scope (assistant
  proposal): the server sends the cells added and removed since the
  barrier revision each session last received, under the one
  `world_static_revision`; T28.F02's per-session cursor
  (`transport/session.rs`) records only full `world_static` deliveries, so
  F03 extends delivery tracking to barrier revisions and keeps that cursor
  for static-base validity. A session that is behind gets the full mask, or
  the full `world_static` when other static content changed. The frontend
  flips those cells in its mask and repaints only them on the cached
  barrier layer. Paint strokes take the same path, and F03 retires the
  painting client's unconditional full snapshot after each stroke
  (`frontend/src/hooks/usePaintInteraction.ts` `flushStroke`) for a
  subscribed client. The fertility layer keeps its cache across a
  barrier-only revision instead of keying on the shared static revision
  (`frontend/src/components/WorldViewport.tsx`, `renderer.ts`
  `ensureFertilityLayer`). Placement in T28 and the priority position after
  T28.F02 are planner proposals. Verification (proposal): benchmark `none`
  (no simulation trajectory or cost change), slow tests `not run`; fixtures
  for a creature edit reaching a subscriber as a diff, a lagged session
  falling back to the full mask, a successful paint stroke updating the
  painter without a full snapshot, and a renderer test that a diff repaints
  only its cells and leaves the fertility layer cached with the overlay on.
