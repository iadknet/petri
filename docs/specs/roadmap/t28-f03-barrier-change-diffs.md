# T28.F03 — Barrier Change Diffs

**Status**: Complete
**Last updated**: 2026-11-04
**Feature**: T28.F03
**Track**: [T28 — Niche Construction](../../roadmaps/t28-niche-construction.md)

## Goal

A dig, build, death drop, paint stroke or pattern apply reaches each
subscribed client as the barrier cells that changed since the mask that
client last received, and the client patches its barrier grid and its cached
barrier layer cell by cell. A one-cell edit no longer resends the whole mask
(about 320 KB at 1600²), rebuilds the barrier layer, or rebuilds the
fertility layer while the overlay is on. A session whose change is larger
than the mask gets the full mask; one behind the static base gets the full
`world_static`. A painting client that is subscribed takes its own stroke
from the WebSocket and fetches no snapshot.

## Non-Goals

- Diffs for food, fertility, dimensions or food types: a non-barrier static
  change still sends the full `world_static`.
- Changing the mask's wire encoding (an array of bytes), the HTTP snapshot,
  the paint or pattern rules, or which edits count as barrier changes.
- Changing the lagged-receiver path: a `RecvError::Lagged` receiver still
  resumes from a primed batch (T28.F02).
- Backward compatibility: the protocol version advances and the frontend's
  decoded barrier list is replaced, not kept beside.

## Inputs and Invariants

| Input | Where | What it fixes |
| --- | --- | --- |
| Row and Notes | `t28-niche-construction.md` F03 row, the fourth Track Success Criterion, Notes "F03 (user, 2026-11-03)", "F01 lands `WorldState::place_barrier/remove_barrier` …" | cells added and removed since the session's last revision under the one `world_static_revision`; full mask or full `world_static` for a session that is behind; paint takes the same path and retires the painter's snapshot; fertility layer kept across a barrier-only revision; the four fixtures; benchmark `none`, slow tests `not run` (planner proposals the user confirmed with the row) |
| Track design review | [t28-f03-design-review.md](../../progress/readings/t28-f03-design-review.md) F1, F2, P1 | the paint-snapshot retirement, the fertility cache, delivery tracking beyond full deliveries |
| T28.F02 | spec invariant 10 (publication), Architecture | `publish_ws_frame`'s barrier-only change, `static_base_revision`, the session's full-static cursor, `world_barriers`, the lagged primed batch, `PROTOCOL_VERSION` `v3alpha22` now |
| Code | `v3-server/src/{query/{projection,cache}.rs, transport/{session,protocol}.rs, ws.rs, http/{paint,pattern}.rs, types.rs}`; `frontend/src/{adapters/worldFrame.ts, stores/worldView.ts, hooks/{useViewSubscription,usePaintInteraction,usePatternPreview}.ts, canvas/{renderer,renderModel}.ts, components/WorldViewport.tsx, types/protocol.ts}` | the shapes named below |
| Readings | [t28-f03.md](../../progress/readings/t28-f03.md) | options weighed, audit A1–A4, challenge rounds |

The invariants state the closing state. A cell index is the barrier mask's
bit index, `y * width + x` (`query::cache::build_barrier_mask`).

| # | Invariant | Rule |
| --- | --- | --- |
| 1 | **Shared mask** | `ProjectionSnapshot.barrier_mask` is an `Arc<[u8]>`; `publish_ws_frame` reuses the previous snapshot's `Arc` when the next mask is equal, so retained snapshots that change no barrier share one mask (and sessions holding it share it too). Revision and change classification are T28.F02's, unchanged. |
| 2 | **Delivered barrier state** | `TransportSession` records, beside the full-static revision it keeps for base validity, the mask it last delivered and that mask's `world_static_revision` (audit A3); every `world_static`, `world_barriers` and `world_barrier_diff` it is sent updates both. |
| 3 | **Delivery rule** | `TransportSession::prepare_static_delivery` is the one decision, made against the snapshot it is given: a `Full` notice (a full static change or the primed notice), or a full-static revision absent or below `static_base_revision` → `Full`; a delivered revision equal to the snapshot's `world_static_revision` → nothing; otherwise → `Barriers` carrying the previously delivered mask and its revision. A notice the session already answered sends no static message, and a session that skipped publications is answered from its own state. |
| 4 | **One diff** | `query::cache::barrier_mask_diff(previous, next, max_cells) -> Option<BarrierMaskDiff { added: Vec<u32>, removed: Vec<u32> }>` (ascending cell indices; `added` set in `next`, `removed` cleared) is the one comparison; `None` when more than `max_cells` cells differ. `ws.rs` computes it outside the session lock and sends a diff only when its encoded message is no larger than the `world_barriers` message would be: exactly when `5 × cells + D ≤ mask bytes`, so `max_cells = (mask bytes − D) / 5` and a mask smaller than `D` (a tiny world) skips the comparison and gets the full mask, because MessagePack (`rmp_serde`) writes an index above 65,535 in five bytes and a mask byte in at least one, and `D` is a named constant of at least the diff message's extra encoded bytes over `world_barriers` (its extra field names, the `from` revision and the two array headers; 64 suffices). `None` sends `world_barriers` with the full mask. Applying a diff to `previous` yields `next`. |
| 5 | **Wire** | `ServerMessage::WorldBarrierDiff { protocol_version, projection_revision, from_world_static_revision, world_static_revision, tick, added, removed }`; `WorldBarriers` (the full mask) and `WorldStatic` are unchanged. `PROTOCOL_VERSION` `v3alpha23`; generated types regenerated. |
| 6 | **Barrier grid** | `frontend/src/adapters/barrierGrid.ts` owns the client's barrier state (audit A1): `BarrierGrid { width, height, bits: Uint8Array, revision, patches }`, built once from a full mask (`world_static`, `world_barriers`, an HTTP snapshot) and patched by a diff whose `from_world_static_revision` equals its `revision`: the patch writes `bits` in place and returns a new grid value sharing them, at the diff's revision, with the diff's changed cells appended to `patches` (the last 16 kept). It is the one decoder of the mask; `worldFrame.ts`'s decoded list and its payload-keyed cache are removed, and `Frame.barriers` is the grid. |
| 7 | **Store** | `useWorldViewStore` holds the grid. `applyWorldBarrierDiff` accepts a diff by static revision alone: a diff at or below the grid's revision is ignored; one from the grid's revision is applied; one from any other revision is a gap and returns `false`, on which `useViewSubscription` re-sends its active view request, whose priming sends a full `world_static`. |
| 8 | **Barrier layer** | `WorldRenderer.ensureBarrierLayer` keeps a cache keyed on the grid's `bits` identity, dimensions and revision. When the bits are the same and `patches` covers every revision since the cached one, it repaints only those cells on the cached layer (a barrier pixel set, a cleared pixel erased); otherwise it rebuilds from `bits`. The hatch iterates the visible cells against `bits` instead of every barrier. |
| 9 | **Fertility layer** | `ensureFertilityLayer` keys on the fertility grid's identity and the world dimensions (audit A2); the barrier path keeps the payload's `food_fertility_u8` array, so a barrier-only revision with the overlay on keeps the fertility layer. `FertilityOverlay.worldStaticRevision` and `buildRenderModel`'s `fertilityRevision` are removed. |
| 10 | **Edits from this client** | `usePaintInteraction` `flushStroke` and `usePatternPreview` `applyPattern` (the same paint tool through `Simulation::apply_paint`, audit A4) fetch no snapshot after a successful edit while the client holds an active view subscription on a connected socket (`useViewSubscription` owns that state); the publication the edit triggers delivers the view and the barrier change. Without a subscription they fetch the snapshot as today. |
| 11 | **Reference docs** | `v3-server-api-protocol-spec` (messages, version) and `v3-server-query-projection-spec` §5 (delivery rule) are brought to the code. |

## Architecture

Owners touched ([`docs/architecture.md`](../../architecture.md) section 2):
`v3-server` (transport and sessions: the delivered barrier state and the one
delivery rule in `transport/session.rs`, the diff message in
`transport/protocol.rs`; query projections: the shared mask in
`query/projection.rs` and the mask comparison in `query/cache.rs`, beside
`build_barrier_mask`, which owns the cell-index encoding) and the `frontend`
(rendering over the server API). Shared rules this feature changes and their
owners: barrier delivery, owned by `TransportSession::prepare_static_delivery`
and applied by `ws.rs` `build_server_message_batch`, the only caller, which
now reads the session's state rather than the notice alone; the mask
encoding, owned by `query::cache::build_barrier_mask` and interpreted on the
client by `barrierGrid.ts` alone, replacing `worldFrame.ts`'s decoder.
World-static invalidation stays `publish_ws_frame`'s (T28.F02). The frontend
recomputes no simulation rule: it applies cell sets the server derived from
applied world state. No boundary changes, section 5 lists no debt these
modules carry, and `docs/architecture.md` is unchanged.

## Telemetry

No metric or trace changes: the feature changes nothing a simulation run
does, and its effect is on the wire and the canvas.

| Signal | Kind | Source | Context carried |
| --- | --- | --- | --- |
| `world_barrier_diff` WebSocket message | wire record per barrier change per session | the session's delivered mask and the published snapshot | `from_world_static_revision`, `world_static_revision`, `projection_revision`, `tick`; protocol `v3alpha23` |
| `world_barriers` / `world_static` | existing wire records | the delivery rule's fallbacks | existing |

## Verification Plan

**Question.** Does a one-cell barrier edit reach a current subscriber as a
one-cell diff that the client patches without rebuilding its barrier or
fertility layer? A fixture that shows a current session sent the full mask
or `world_static` for a barrier-only change, a client mask differing from
the server's after a diff, or a full layer rebuild on a diff whose history
the grid's `patches` cover would show it wrong.

| Check | Declared | Reason |
| --- | --- | --- |
| Benchmark profiles | `none` | transport and rendering only: no simulation trajectory or simulation cost changes (workflow table, row `none`). |
| Slow tests (`make rust-test-slow`) | `not run` | no change to `crates/v3-lab`. |

## Implementation Tasks

- [x] Server: shared mask (inv. 1), `barrier_mask_diff` (inv. 4), the
      session's delivered barrier state and delivery rule (inv. 2–3), the
      diff or full-mask choice in `ws.rs`, `WorldBarrierDiff` and
      `v3alpha23` (inv. 5); regenerate the frontend's generated types.
- [x] Frontend: `barrierGrid.ts` and the `Frame` change (inv. 6), the store
      and the gap re-subscribe (inv. 7), the patched barrier layer and the
      visible-cell hatch (inv. 8), the fertility cache key (inv. 9), the
      paint and pattern edits (inv. 10).
- [x] Reference docs (inv. 11).
- [x] Tests (Verification below), written first.

## Verification

- [x] `cargo test -p v3-server`: `barrier_mask_diff` round-trips (applying
      the diff to `previous` gives `next`) and returns `None` above the cap;
      a creature's dig and build committed in a tick reach the subscribed
      client as one `world_barrier_diff` with exactly those cells and the
      from/to revisions (T28.F02's publication fixture, updated); two
      barrier publications before the session reads give one diff from the
      session's revision; a repeated notice sends no static message; a
      change above the cap sends `world_barriers`, and at the cap's worst case
      (indices above 65,535, an all-zero next mask) the encoded diff message
      is no larger than the encoded `world_barriers` message; a session behind the base
      gets `world_static`; a `Lagged` receiver gets the primed batch; a failed
      subscribe-response send still removes the session.
      Passed 2026-11-04: lib 73, `server` 111, other targets 14; the diff
      properties are proptests in `query::cache`, the delivery rule is
      `transport::session`'s and `ws.rs`'s unit tests, the dig/build and
      paint fixtures are in `tests/server.rs`.
- [x] `npm run test` in `frontend/`: grid build and patch, gap detection and
      the re-subscribe; set-cell traversal skips mask padding; a renderer test that a one-cell diff repaints only
      that cell on the cached barrier layer and leaves the fertility layer
      cached with the overlay on; a stroke and a pattern apply call no
      snapshot when subscribed and one when not. Passed 2026-11-04: 109
      files, 714 tests (`barrierGrid.test.ts`, `worldView.test.ts`,
      `renderer.render.test.ts`, `useViewSubscription.test.ts`).
- [x] `cargo fmt --all --check`, `cargo check --workspace --all-targets`,
      `make rust-clippy`, `npx tsc -b` and `npm run lint` (four existing
      `noArrayIndexKey` warnings in untouched files, no errors): clean
      2026-11-04.
- [x] `make check` in the worktree: exit 0 at tested commit 0a1116ebe.
- [x] Benchmark profiles: Not run: Verification Plan.

## Performance and Goal Impact

**Predeclaration — written before the run.** Not a mechanism feature: no
creature, world or cost changes, so no indicator can move and no profile is
run. Server cost per barrier-changing publication is one comparison of two
masks per subscribed session (320 KB at 1600²), in place of encoding and
sending that mask. Retained snapshots that change no barrier share one
mask; each publication still builds a candidate mask to compare. Client cost per diff is proportional to the changed cells while `patches`
covers the renderer's cached revision, and one rebuild from `bits`
otherwise.

**Measured verdict.** Not run: Verification Plan.

- Full readings: [`docs/progress/readings/t28-f03.md`](../../progress/readings/t28-f03.md).

## Success Criteria

- [x] A creature or paint barrier edit reaches each current subscriber as a
      `world_barrier_diff` of the cells it changed, and the client patches
      its grid and barrier layer cell by cell.
- [x] A session whose change exceeds the mask gets the full mask; one behind
      the static base gets the full `world_static`.
- [x] The fertility layer survives a barrier-only revision with the overlay
      on, and a subscribed painter fetches no snapshot after an edit.

## Notes for AI Agents

- Decision: in-feature refactors A1–A4 of the
  [readings audit](../../progress/readings/t28-f03.md) are this feature's
  scope (invariants 3, 6, 9, 10).
- Decision: after round 3 ended not-ready on F1's size fallback, the user authorized a fourth confirmation round on 2026-11-04 ("Run one more round"); that round (`scratchpad/codex/t28-f03-round4.md`) confirmed every disposition, including invariant 4's full-mask fallback for mask bytes < `D`, with verdict `ready`.
- Decision: the store's `worldStatic` is `WorldStaticBase` (the payload
  without `barrier_mask`) and the barrier mask lives only in the store's
  `barriers` `BarrierGrid`; code reading barriers reads the grid, never the
  static payload.
- Decision: the final review raised three P1s (lens 1: a failed subscribe
  send skipped session cleanup; lens 2: a protocol/barrierGrid type cycle and
  renderer-side mask decoding), all fixed in 0a1116ebe; lens 3 raised none,
  and no review raised a P2 or P3.
- Cost: `/usage` totals not recorded; implementer passes 3 (build,
  self-review, remediation) with 2, 2 and 2 advisor consults; 3 spec-owner
  resumes after the Plan step; 4 Codex challenge rounds (the fourth
  user-authorized), final verdict `ready`; review findings lens 1 P1×1,
  lens 2 P1×2, lens 3 none.
