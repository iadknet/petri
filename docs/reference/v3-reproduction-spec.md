# V3 Reproduction Spec

Reference specification for reproduction flow, offspring drafting, and spawn
resolution in V3.

Status: Active

Related references:
- `v3-creature-identity-spec.md`
- `v3-creature-lifecycle-spec.md`
- `v3-tick-orchestration-spec.md`
- `v3-mutation-spec.md`
- `v3-genome-spec.md`
- `v3-evolution-observability-spec.md`
- `v3-mesh-execution-spec.md`
- `v3-runtime-config-spec.md`
- `v3-world-grid-spec.md`
- `v3-phenotype-spec.md`

---

## 1. Purpose and Scope

This document defines:
- Reproduction action flow at action-application time.
- Offspring draft contract.
- Inheritance rules.
- Spawn validity and rejection semantics.
- Required reproduction telemetry semantics.

This document does not define:
- VM/graph cognition internals.
- Mutation operator internals (covered in `v3-mutation-spec.md`).
- Top-level turn queue ordering/arbitration (covered in
  `v3-tick-orchestration-spec.md`).
- World/grid coordinate, edge-mode, or occupancy primitive semantics
  (covered in `v3-world-grid-spec.md`).
- Telemetry storage/transport implementation details.

---

## 2. Reproduction Ownership

```text
[tick turn order]
  owns action ordering and first-processed-wins behavior
         |
         v
[reproduce action apply]
  target_opt = resolve_neighbor(parent_position, direction, world.edge_mode)
  if target_opt is None:
    reject RejectedInvalidTarget
    return
  target_position = target_opt.unwrap()
  checks is_valid_spawn_cell(target_position, current_world_state)
  if invalid:
    reject RejectedInvalidTarget
    return
  enforces population cap before age or energy charges
  if cap reached:
    reject RejectedPopulationCap
    return
  validates minimum parent age gate
  if age validation fails:
    reject RejectedAgeConstraints
    return
  validates energy gate + litter, then charges cost and transfer
  if energy validation fails:
    reject RejectedEnergyConstraints
    return
  build OffspringDraft
  call MutationEngine unconditionally on child genome
    (MutationEngine internally draws the requested event count)
  spawn child immediately, mutate occupancy now
```

---

Mutation supply is owned by `v3-mutation-spec.md` and configured by
`v3-runtime-config-spec.md`. The engine has one supply rule (T11.F19,
T11.F20), drawn per chromosome, brain then body (T29.F02, T29.F04): every
unit the parent carries is an independent chance of one event at its
chromosome's rate, `per_unit_rate` for a brain unit and `body_per_unit_rate`
for a body gene ([`v3-runtime-config-spec.md` Section 3](v3-runtime-config-spec.md#3-mutation-tuning-fields-canonical), which holds the values), so a larger genome pays its
size in exposure. The
drift walk draws the same rule on the founder's 80 brain and 7 body units
whatever the walked genome's size, so its exposure is an instrument constant. Requested events become attempts;
skipped events are not extra requests, and applied count governs downstream
mutation effects. Compare both conditional mutated-birth outcomes and absolute
outcomes per all births when interpreting this supply.

## 3. OffspringDraft Contract

`OffspringDraft` minimum fields:

- `position` (target spawn position)
- `initial_energy` (post-transfer child energy, scalar `f32`: the
  transfer of step 7, at least `energy.lifecycle.initial_energy`)
- `generation` (`parent.generation + 1`)
- `lineage_id` (the parent's, the child's provenance)
- `genome` (parent genome copy after mutation application, the body
  chromosome included: colour, kin tag, capacity, both shares and both
  memory masks)
- `memory` (the parent's shared memory filtered by the parent's provisioning
  mask and the child's uptake mask, T29.F03)
- `graph_state` (empty map at spawn)

Constraints:
- Draft creation must not mutate world occupancy state.
- Draft creation must not allocate `CreatureId`; that runtime identifier is
  assigned on successful immediate spawn.

---

## 4. Inheritance Rules

### Memory

- A child's shared-memory slot `i` holds the parent's value exactly when bit
  `i` of the parent's provisioning mask and bit `i` of the child's uptake
  mask are both set, and `0.0` otherwise (T29.F03): conception captures the
  parent's memory filtered by the parent's own provisioning mask (its genome
  before this birth's mutation), and finalization filters that payload by the
  child's uptake mask (its mutated genome). A provisioning mutation shows in
  the mutant's children, an uptake mutation in the mutant itself. The
  founder's all-on masks pass every slot. `prev_shared_memory` starts zeroed.
- Parent and child memory diverge after spawn.

### Genome

- Child genome starts as parent genome copy.
- Mutation is applied through `MutationEngine` only after spawn target validity
  and energy/transfer validation both succeed.

### Graph state

- Newborn temporal state, eligibility traces (zero), visited flags and
  dispatch history start empty. Shared memory follows the separate memory
  rule above.
- Before mutation the parent's learned state captures the birth payload's
  seeds (T25.F06, T25.F12, T29.F01): the value of each initialized edge
  learner and each initialized scale learner, keyed by its learnable
  identity (mesh node index and `Edge(occurrence)` or `Scale(bundle)`);
  nothing for a backend with no initialized learner. Parent flags do not
  restrict the capture. The payload also carries the parent's shared memory
  filtered by its provisioning mask (T29.F03);
  no genome type holds a seed.
- Every structural edit returns its inheritance mapping (T29.F01): for each
  learnable of the edited genome, `Keep`, `Copy` (a duplicated edge, node or
  whole mesh node), `Compose` or `Fresh`. The engine composes a committed
  event's mapping into the birth's; a rejected event's vanishes with its
  edits. A pushed edge, node or bundle is `Fresh`, a removed one drops, a
  group relocation moves its members' identities with them, and an identity
  split keeps the consumer's identity while the new identity edge is
  `Fresh`. A mesh node removal shifts later nodes' identities, a node or
  slice copy copies every learnable of a copied Graph backend, and a swapped
  or appended backend is `Fresh`.
- A detached member is `Compose` (T25.F07): when the edge or its group
  carries a value, `compose(edge value or own weight, group value or
  scale, pattern)`, reading no flag and clamping nothing; with neither,
  none.
- A weight write, a source-changing retarget and an edge reading a removed
  compute node are `Fresh` and a scale write makes the group's scale
  `Fresh`; a same-source retarget, a kind change, a learning-attribute change
  (a `retention` write included, T25.F09) and a policy or `credits` change
  keep it.
- Finalization applies the birth's mapping to the payload's seeds; the
  child's constructor then reads the child's own learning layout, built once
  after its mutation (T25.F12): an edge learner whose effective learning is
  Lamarckian and that has a seed starts at the seed clamped by its clamp and
  counts as initialized; every other edge learner, a Darwinian one with a
  seed included, starts at its child genomic own weight clamped by its
  clamp, uninitialized until its backend's first visit. A scale learner
  starts at `clamp(seed, ±clamp)`, initialized, when its `scale_learning` is
  Lamarckian and the bundle has a seed, else at `clamp(genomic, ±clamp)`;
  one without contributors is seeded and captured like any other. That start
  is each learner's birth value, toward which it decays (T25.F09, graph
  backend spec Section 13). A seed the child has no Lamarckian learner for is
  dropped. Only seeded learners are initialized before that visit.
- Reproduction writes no runtime field and never changes the parent's state;
  a built creature's genome carries no seeds, and runtime arrays do not define
  homology.

### Body

- The body is the genome's body chromosome (T29.F02): the child's is the
  parent's after the body's own supply, one trial per body gene at
  `body_per_unit_rate` after the brain's events, each on a uniformly drawn gene (`v3-mutation-spec.md`,
  body chromosome); no body draw depends on the brain's events.
- Conception then clamps the three scalars to the ranges in force (the
  capacity to `[energy.capacity.min, energy.lifecycle.max_energy]`, each share
  to `[exchange.share_min, 1]`), so a live patch of a bound reaches the next
  generation without a draw.
- The child inherits `lineage_id` unchanged from the parent; a `KinTag`
  event flips one bit of `kin_tag` (`v3-creature-identity-spec.md`).

### Inventory

- Child inventory is empty at spawn unless future feature docs specify
  inheritance.

---

## 5. Energy Transfer Contract

Reproduction action semantics (T16.F02):
- Every reproduce attempt first pays its effort,
  `action_effort(energy.costs.reproduce_attempt_cost, complexity, age)`, never
  below `NoOp`'s, before any gate (target, population cap, age, energy,
  litter). Every later step reads the post-effort energy.
- After target validity and age succeed, the replication cost is computed
  according to energy config, and the minimum reproduction energy gate is
  evaluated on the parent's post-effort energy minus that cost. Nothing more
  is charged yet.
- The child transfer is the action's `energy_transfer_fraction` (a value in
  [0, 1] after decode) times the parent's post-effort energy minus the cost,
  clamped by the configured offspring transfer cap; a litter under
  `energy.lifecycle.initial_energy` is not conceived.
- A rejection on any branch spawns no child and the parent pays the attempt
  effort and nothing more: never the replication cost or a transfer.
- Only after both gates pass does the parent pay the replication cost and
  then the transfer, so a conception pays effort, cost and transfer as three
  successive subtractions.
- Energy/lifecycle config values are continuous scalar units (`f32`) as defined
  in `v3-runtime-config-spec.md`.

This document defines semantics only; exact field names/constants live in core
runtime config contract: `v3-runtime-config-spec.md`.

---

## 6. Immediate Reproduce Action Resolution

### Action-time flow (unified sequence)

```text
[reproduce action emitted]
  0. pay effort = action_effort(energy.costs.reproduce_attempt_cost,
     complexity, age) from parent (sink ActionReproduce, flow
     action_charges.reproduce; on a rejection also
     failed_action_effort.reproduce); every later step reads the
     post-effort energy
  1. resolve target with resolve_neighbor(parent_position, direction, edge_mode)
     -> unresolved : [reject RejectedInvalidTarget; return]
  2. check is_valid_spawn_cell(target, current_world_state)
     -> invalid    : [reject RejectedInvalidTarget; return]
  3. enforce population cap
     -> reached : [reject RejectedPopulationCap; return]
  4. enforce minimum parent age
     -> below threshold : [reject RejectedAgeConstraints; return]
  5. compute cost = energy.costs.reproduce_cost scaled by the complexity and
     age multipliers and by the genome replication cost factor
     (1 + energy.lifecycle.genome_replication_cost_per_unit
        * max(genome_size() - 87, 0)), and after_cost = post-effort parent
     energy - cost; nothing more is deducted yet
  6. enforce energy.lifecycle.min_reproduce_energy gate on after_cost
     -> below threshold : [reject RejectedEnergyConstraints; return]
  7. compute transfer = min(energy_transfer_fraction * after_cost,
                           energy.lifecycle.default_offspring_energy)
     (energy_transfer_fraction is in [0, 1], so after_cost >= transfer)
     -> reject if transfer <= 0.0
        or transfer < energy.lifecycle.initial_energy
     -> [reject RejectedEnergyConstraints; return]
        (counted in reproduction_actions_rejected_litter_total too)
  8. pay cost from parent, then deduct transfer from parent, as two successive
     subtractions; the extra cost energy is burned, not transferred
     -> result Conceived; the parent stores one pending birth
        (direction, litter energy = transfer, deliver_tick = T + h,
         h = ceil(genome_size() * gestation_ticks_per_founder_genome / 87))
     -> h >= 1 : the rest of the parent's action queue for tick T is
        discarded (no penalty, no log entry); steps 9-12 run at delivery
     -> h == 0 : delivery runs now at the validated target and the queue
        continues (rate 0.0, the pre-gestation engine)
  [hold, ticks T+1 .. T+h, at the parent's Phase 2 slot]
     -> parent energy <= 0 : remove it; the litter is lost
     -> tick >= deliver_tick : deliver (below), then clear the pending birth
     -> the parent's action queue is skipped
  [delivery]
     -> population at max_creatures : litter lost
     -> cell = resolve(stored direction) if valid, else the first valid cell
        in Direction::ALL order from the parent's position; none : litter lost
     -> the child's heading (T11.F30) is the direction of that cell from the
        parent: the stored direction, or the fallback cell's; a span-0 birth
        takes the validated Reproduce direction; never the parent's heading
     -> build OffspringDraft with initial_energy = litter energy, reading
        every inherited field from the parent now
  9. call MutationEngine unconditionally on the child genome under the
     config's body ranges -> MutationSummary (MutationEngine draws the
     brain's and then the body's requested event counts; see
     v3-mutation-spec.md Section 4.1)
 10. clamp the child's capacity and shares to the ranges in force
     (idempotent when no bound changed)
 11. derive the provenance: lineage_id unchanged, generation + 1, the
     birth's operators and edge class
 12. finalize the zygote (creature::birth, Zygote::finalize) with the whole
     litter on the cell, which caps the child's energy at its own capacity
     and returns the excess, booked to
     energy_flows.offspring_capacity_overflow (the cap is not observed as
     an energy change of the child)
 13. place the child: occupy the cell now and open its action log
 14. book the capped energy to energy_flows.offspring_energy_credit
```

Energy identity (T26.F02): at any tick
`parental_transfer_debit = offspring_energy_credit + offspring_capacity_overflow + gestation_lost + pending litter stock`,
where the pending stock is the living parents' `pending_birth.litter_energy`,
within the `f32` rounding of each conception's debit.

Energy config field names/defaults are canonical in `v3-runtime-config-spec.md`
Section 4. This unified sequence supersedes cross-referencing between files for
the reproduction energy flow.

### Validity gate semantics

Spawn validity is evaluated at the moment the reproduce action is applied.

Canonical gate sequence:
1. Resolve target with
   `resolve_neighbor(parent_position, direction, world.edge_mode)`.
2. If target is unresolved, reject as `RejectedInvalidTarget`.
3. If resolved target cell is barrier-blocked, already occupied, or otherwise
   not spawnable at that moment, reject as `RejectedInvalidTarget`.

Out-of-bounds rejection applies only when `world.edge_mode = bounded`; when
`world.edge_mode = wrap`, neighbor resolution wraps into an in-bounds cell.
Canonical edge handling and occupancy/barrier validity semantics are owned by
`v3-world-grid-spec.md`.

Same-tick contention is handled by normal action ordering: if an earlier
processed action has already changed occupancy, later reproduce actions observe
that updated state and fail the same invalid-target gate.

Every rejected attempt has already paid its step-0 effort and pays nothing
more: no replication cost and no transfer.

If target validation fails:
- No `OffspringDraft` is created.
- No mutation event is attempted for that failed reproduce action.

If minimum-age validation fails:
- Reproduce is rejected as `RejectedAgeConstraints`.
- No replication cost is charged for that attempt.

If the energy gate fails (step 6 on post-effort `energy - cost`, or step 7 on
the litter floor):
- Reproduce is rejected as `RejectedEnergyConstraints`.
- No replication cost and no transfer is charged for that attempt; the
  parent's energy is its post-effort energy, and
  `energy_flows.action_charges.reproduce` and
  `energy_flows.failed_action_effort.reproduce` each rise by the effort's
  applied debit only.

### Gestation loss rule (T03.F12)

A conceived litter that never becomes a child is lost: its energy is added to
`energy_flows.gestation_lost` and one of `gestations_lost_parent_death_total`
(the parent was removed by any path before delivery),
`gestations_lost_no_cell_total` or `gestations_lost_population_cap_total` is
incremented. A lost birth is not a death: no `DeathCause`, no mortality
record, no child. The parent is never held past T+h. The action's outcome
(`ActionSuccess`) is recorded at conception; `OffspringSuccess`,
`offspring_spawned_count` and `reproduction_actions_spawned_total` at
delivery.

### Ownership boundary

- Action ordering/arbitration is owned by `v3-tick-orchestration-spec.md`.
- Reproduction owns child drafting, identity/phenotype mutation trigger timing,
  and spawn-target validity checks during reproduce action application.
- World/grid low-level validity primitives are owned by
  `v3-world-grid-spec.md`; reproduction consumes those primitives via
  `resolve_neighbor(...)` + cell-level spawn validity checks.
- Identity state and kin-tag mutation semantics are owned by
  `v3-creature-identity-spec.md`.
- Advisory prechecks may exist for UX/perf, but authoritative
  acceptance/rejection is emitted at action-application time.

### `ReproductionActionResult` minimum enum

- `Conceived`
- `RejectedInvalidTarget`
- `RejectedAgeConstraints`
- `RejectedEnergyConstraints`

---

## 7. Required Telemetry Hooks

Reproduction processing must emit required minimal data defined in
`v3-evolution-observability-spec.md`.

At minimum:
- Reproduction action attempt count (increment once per emitted reproduce action,
  regardless of later target/energy/mutation/spawn outcome).
- Spawned (delivered) count.
- Rejected count by `ReproductionActionResult` reason.
- Gestation counts: started, delivered, lost by parent death, lost for no
  cell, lost at the population cap, and held creature-ticks.
- Accounting invariants: `attempted = rejected + gestations_started` and
  `gestations_started = gestations_delivered + the three lost counts +
  pending births`; `gestations_delivered = spawned`. At gestation rate `0.0`
  started equals spawned, so `attempted = spawned + rejected` holds.
- Optional per-action event records for debugging.

---

## 8. Policy References

- Project-level determinism scope is canonical in root `AGENTS.md`.
- V3 runtime cognition reproducibility controls are canonical in
  `v3-mesh-execution-spec.md` (`Test-Mode Reproducibility Notes`).
- V3 tick ordering/arbitration reproducibility controls are canonical in
  `v3-tick-orchestration-spec.md` (`Test-Mode Reproducibility Notes (Tick
  Arbitration)`).
