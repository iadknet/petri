# T30.F17 — The Genome Owns Its Nodes

**Status**: Complete
**Last updated**: 2026-11-01
**Feature**: T30.F17
**Track**: [T30 — Core Boundaries](../../roadmaps/t30-core-boundaries.md)

## Goal

Offspring inherit, mutate and run exactly as before, with a genome's node
list and node identities changed only through the genome's own operations.
`CreatureGenome` has no public field: its nodes and entry are read through
accessors, a node's contents are edited in place through a `NodeMut` handle
that cannot replace the node, and every add, remove or reorder is a genome
operation that returns its inheritance mapping. No reader, lab probe or test
outside `genome` can change the node list behind that mapping, the
architecture check fails if such a field becomes public again, and every pin,
deterministic block and existing test value is identical to main's.

## Non-Goals

- No `NodeId` keying of `InheritanceMapping`, `LearnableId` or `Seeds`
  (invariant 6).
- No change to what a node's parts allow: declarations through the node's
  operations (private since T29.F01), the backend through `backend_edit`'s
  `&mut BackendDef` and the Graph's and VM's own operations, route targets as
  a list. Replacing a node's backend in place stays possible; only tests do
  it, and the Graph aggregate's own handle is not this row.
- `NodeGenome`'s public `node_id` and `targets` stay: on an owned node they
  are construction, and a genome's node exposes them only read-only (and
  `targets` through `targets_mut`).
- No new validation: entry resolution, dangling targets and loaded genome
  files are checked exactly as today.
- No change to `CreatureGenome::new`, deserialization or the serialized form
  (field names are unchanged, so lab genome files load the same).

## Inputs and Invariants

Inputs: the T30 row and its F17 Notes entry (user, 2026-10-29), T29.F01's
audit row A11 and the `WORKAROUND(T30.F17)` marker at `genome/mod.rs:250`,
the [F11 spec](t30-f11-operators-report-their-own-edits.md) (behavior
preservation in the same shape), `docs/architecture.md` rule 1 and debt G28,
and the code on `f798ce9b7`. The field-access census, the options weighed and
the preparatory audit (A1–A6) are in the
[readings](../../progress/readings/t30-f17.md).

Invariants:

1. **No public field.** `CreatureGenome`'s `entry_node_id`, `nodes` and
   `body` are private. Code in `genome` and its descendant modules (their
   tests included) is the owner and keeps field access; everything else uses:

   | Operation | Purpose |
   | --- | --- |
   | `nodes(&self) -> &[NodeGenome]` | read the node list in index order |
   | `entry_node_id(&self) -> NodeId` | read the entry |
   | `set_entry_node(&mut self, NodeId)` | the one entry writer: MutateEntry (`mutation/topology/structural.rs:105`) and the bypass probe |
   | `node_mut(&mut self, usize) -> Option<NodeMut<'_>>`, `nodes_mut(&mut self) -> impl Iterator<Item = NodeMut<'_>>` | edit node contents in place |
   | `remove_node`, `append_node`, `copy_node_attached`, `clone_slice` (`genome/mesh_edit.rs`), `splice_node`, `add_route_branch`, `add_feedback_route` (`genome/routes.rs`) | the only node-list edits, each returning its `InheritanceMapping`, unchanged |
   | `CreatureGenome::new`, deserialization | construction, unchanged |

   No `&mut Vec<NodeGenome>` or `&mut [NodeGenome]` leaves `genome`: a slice
   would permit `swap`, a reorder.

2. **`NodeMut` cannot replace its node.** `NodeMut<'a>` (in `genome`, beside
   `CreatureGenome`, following `EdgeMut` and `BundleMut` in
   `genome/cgp/container.rs`) wraps the genome's node privately, implements
   `Deref<Target = NodeGenome>` and no `DerefMut`, and offers
   `backend_edit` (also in a consuming form where a caller returns the
   borrow), `targets_mut` and the node's declaration operations (`add_sensor`,
   `add_bundle`, `prune`, `swap` from `genome/node_edit.rs`). It never yields
   `&mut NodeGenome`, so it cannot assign the node, change its `node_id` or
   touch the list. Mutation helpers that take a genome's node
   (`mutation/input_ref/mod.rs`, `mutation/graph/bundle.rs`,
   `graph/operators.rs::graph_node_mut`, `graph/mod.rs::node_mut`) take
   `NodeMut`; `&mut NodeGenome` remains only for owned nodes under
   construction.

3. **Readers keep their own probe policy, through the owner's operations.**

   | Site | After |
   | --- | --- |
   | `neighborhood/mesh_execution.rs::static_successor_bypass` | the successor is chosen once from the first node with the removed id, as today; then on its clone `remove_node(idx, Some(successor))` for every node with that id (today's `retain` removes all of them, and construction and lab loading admit duplicate ids) and `set_entry_node(successor)` when the entry was that id. Identical result to today's for every genome |
   | `neighborhood/census.rs::with_edge`, `neighborhood/input_use/consumers.rs::ablated` | `node_mut` / `nodes_mut` on their clone |
   | `v3-lab/src/readings.rs::ablate` | `nodes_mut` on its clone |

4. **Authoring is construction.** `simulation/seeding.rs`'s perception mix
   and `v3-lab/src/controllers.rs` (`edit_declarations`, `append_controller`)
   author founder and lab genomes: they build the edited genome from parts
   through `CreatureGenome::new` (`nodes().to_vec()` edited, `body().clone()`)
   rather than overwriting a node in place, and their comments say so. No
   construction runs inside a birth's mutation.

5. **Test fixtures use the same surface.** Tests outside `genome` read
   through the accessors, edit node contents through `NodeMut`, add nodes
   through `append_node` or build their genome through `CreatureGenome::new`.
   No test is deleted or ignored, and every assertion keeps its value.

6. **`InheritanceMapping` keeps positional node indices.** Once invariant 1
   holds, an index changes meaning only through an operation that returns
   the mapping for that change; `LearnableId.node`, `Seeds` and the learning
   layout (`genome/learning.rs`) are positional too, and `NodeId` keys would
   change all of them with no behavior gain.

7. **The check holds the line.** `scripts/architecture-check.mjs` fails on a
   field with any `pub` visibility, bare or restricted, in `CreatureGenome`
   (`genome/mod.rs`), `BodyGenome` (`genome/body.rs`) and
   `CgpGraphBackendDef` (`genome/cgp/container.rs`), the genome root, the
   body chromosome and the Graph aggregate root, and fails when a listed type
   is not found in its file. Its header names the check,
   `scripts/architecture-check.test.mjs` covers a public field, a missing
   type and a passing tree, and section 5 of `docs/architecture.md` names the
   check in place of leaving owner fields to review.

8. **Behavior preserved.** The draw-stream hash
   (`mutation/engine/draw_stream_tests.rs`, `7_718_928_622_008_345_552`),
   `tests/reproducibility.rs`, `tests/viability.rs`, the bench census pins
   (`v3-cli/src/bench/census_pins.rs`), the telemetry family tests, the lab
   tests and every existing assertion pass unchanged.

## Architecture

The feature works in the genome domain (`CreatureGenome`, `NodeGenome`, the
new `NodeMut`) and changes callers in `mutation`, the readers
(`neighborhood/`), `simulation/seeding.rs`, `v3-lab`, `v3-server`, `v3-cli`
and `v3-telemetry`. It pays G28. The shared rule is rule 1 for the node list:
its owner is the genome, whose list operations live in `genome/mesh_edit.rs`
and `genome/routes.rs` and whose node operations live in
`genome/node_edit.rs`; mutation's structural operators
(`mutation/topology/structural.rs`, `routing.rs`) already call them, and the
bypass probe now reuses `remove_node` instead of its own copy. Mutation keeps
sampling in-node edits and applying them through the node's and Graph's
operations, now reached through `NodeMut` (rule 4 unchanged). No dependency
or boundary changes and the desired architecture is unchanged; at closure
section 5 drops G28 and names the new owner-field check.

## Telemetry

Not applicable: no signal, config value or mechanism switch is added, and
every exported series is unchanged.

## Verification Plan

**Question.** F17 claims offspring inherit, mutate and run exactly as before
with the node list private; a gate deterministic block or work counter that
differs from the epoch, or any pin or assertion that moves, would show it
wrong.

| Check | Declared | Reason |
| --- | --- | --- |
| Benchmark profiles | `gate` | The change rewrites how mutation operators and the birth path reach a genome's nodes, and the gate's deterministic blocks and work counters are the cheapest reading of a trajectory or cost change; no population reading is in question. |
| Slow tests (`make rust-test-slow`) | `run` | The change edits `crates/v3-lab` (controllers, readings), whose end-to-end runs are in the slow tier. |

## Implementation Tasks

- [x] A1, A5: make `CreatureGenome`'s fields private; add `nodes`,
      `entry_node_id`, `set_entry_node` and `NodeMut` with `node_mut` and
      `nodes_mut` (invariants 1, 2).
- [x] A2: move mutation's in-node edits and MutateEntry onto `NodeMut` and
      `set_entry_node` (invariant 2).
- [x] A4, A2: the bypass probe through `remove_node` and `set_entry_node`;
      `with_edge`, `ablated` and the lab's `ablate` through `NodeMut`
      (invariant 3).
- [x] A3: seeding's perception mix and the lab controllers as construction
      (invariant 4).
- [x] Move every other reader and test to the accessors, `NodeMut`,
      `append_node` or construction (invariant 5); delete the
      `WORKAROUND(T30.F17)` marker.
- [x] A6: extend `scripts/architecture-check.mjs` and its test; update the
      section 5 sentence and delete G28 in `docs/architecture.md`
      (invariant 7).

## Verification

- [x] `cargo test -p v3-core --test viability` first, then `make check` ->
      exit 0. Viability runs first and passes (30 tests); `make check` exits
      0 at the tested commit `2fed4423e`.
- [x] `make rust-test-slow` -> exit 0 at `2fed4423e` (6 passed).
- [x] `make architecture-check architecture-check-test` -> exit 0; the new
      cases fail on a public owner field, test-gated or not, and a missing
      type (each red before its checker change; 24 of 24 pass).
- [x] `cargo doc -p v3-core --no-deps` -> no warning in
      `mutation/graph/bundle.rs`; the run still exits 101 on main's broken
      `Self::apply` link in `mutation/topology/mod.rs`, which F17 does not
      touch.
- [x] `grep -rn 'WORKAROUND(T30.F17)' crates` -> no match.
- [x] Gate: summary at `docs/progress/features/t30-f17.json`, raw hash and
      byte count in the readings file, no full report staged. Exit 0,
      `severe=false`, verdict above.
- [x] Build and self-review: `cargo check --workspace --all-targets`,
      `cargo fmt --all --check`, `make rust-clippy`, `cargo test -p v3-core`
      (viability first) and
      `cargo test -p v3-cli -p v3-server -p v3-lab -p v3-telemetry` ->
      exit 0.

## Performance and Goal Impact

**Predeclaration — written before the run.** No mechanism is added. Accessor
calls and the `NodeMut` handle inline to today's field accesses, and the
bypass probe does the same removal and redirection through `remove_node`, so
no compute change is expected in either direction. The gate is compared
against the current epoch at the standard thresholds with no re-pin; every
deterministic block and all nine work counters are expected identical, a
differing block is a defect, and a compute regression past the threshold goes
to the spec owner, not to acceptance. No indicator can move; the goal profile
is not run (Verification Plan).

**Measured verdict.** Gate run on `390f4b5c2`: `make bench PROFILE=gate FEATURE=t30-f17`
exited 0, `severe=false`, no threshold level other than `ok`. The `deterministic`
block equals `t31-f01`'s byte for byte in the summary and all nine work counters
are identical to it and to `t29-f03-heritable-memory-inheritance` (0.000000
delta). As predeclared: no compute change, no re-pin. Raw 170161 bytes, sha256
`f73e5c47...261a`; details in the readings file.

- Summary: [gate](../../progress/features/t30-f17.json).
- Full readings: [`docs/progress/readings/t30-f17.md`](../../progress/readings/t30-f17.md).

## Success Criteria

- [x] `CreatureGenome` has no public field, and no code outside `genome` adds,
      removes, reorders or replaces a node of an existing genome except
      through the genome's operations; authoring builds a new genome through
      `CreatureGenome::new`.
- [x] The architecture check fails on a public field of the listed owner
      types, and G28 is gone from `docs/architecture.md`.
- [x] Every pin, deterministic block and existing assertion is identical to
      main's.

## Notes for AI Agents

- Decision: the preparatory audit's six rows (A1–A6) are all `in-feature`.
- Decision: `InheritanceMapping` keeps positional node indices (row note:
  "F17's plan decides"); invariant 6 gives the reason.
- Decision: the architecture check's owner-type list is `CreatureGenome`,
  `BodyGenome` and `CgpGraphBackendDef` (row note: "the spec owner sets the
  list"); all three have only private fields after F17.
- Decision: post-review outcome: the correctness lens's P1 is fixed (the
  owner-field guard covers test-gated fields); the code-health lens's P3 is
  fixed (`bundle.rs` doc links point at `NodeMut`); the design lens has no
  findings.
- Cost: `/usage` totals not collected in this run; 3 implementer passes
  (build, self-review, post-review remediation) with 2, 2 and 2 advisor
  consults; 1 spec-owner resume after Plan (track rollup); 2 Codex challenge
  rounds, final verdict `ready`; review findings: correctness 1 P1, design
  none, code health 1 P3.
