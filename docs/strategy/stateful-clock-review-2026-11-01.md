# T11.F05 and T11.F06 in review: relaxation, the per-visit clock and stateful nodes

**Date**: 2026-11-01
**Question**: Was abandoning graph relaxation at T11.F06 right, was it fixing
the wrong problem, and could the defects have been fixed while keeping
relaxation? Read against the current architecture, the program goals and the
T32 and backpropagation discussions of the same day.
**Method**: two independent adversarial reviews on the same fixed
`adhoc-plan` brief (`scripts/codex-review`, the user's question as the focus):
Codex Sol 6.1 at high effort and a fresh Claude agent running
`$plan-design-review`. Every claim below was then checked against the code at
`2677c9ebb` and the git history. Checkout read-only; no builds or runs.

## Summary

Removing relaxation was right. Under T11.F06's rule that a self or backward
edge reads the previous step, the dependencies inside one visit have no
cycle, so the first ordered pass is already exact and the loop only added
confirmation passes. It fixed half the problem: the defect was that stateful
operators stepped on every relaxation pass and output history was discarded
at every visit, but T11.F06 also froze state at tick start on an assistant
premise ("advances once per world tick", `2ff050c33`) that the user's
requirement R2 reversed sixteen days later (T19.F02). Relaxation could have
been kept only as an equation solver with instant backward edges, which has
no fixed point for a gain-one loop, needs a runtime stopping rule the
2026-09-20 review rejected as a hidden clock, and has no natural analog.

The live finding is one level up. Every pass re-runs the routing chain from
its entry, so a stateful node on the chain steps once per pass, about 2.7
times per tick, and the count follows how many actions the creature
committed. The 2026-09-20 review accepted per-visit stepping on the inference
that "for a DAG-shaped lineage ... nothing changes"; that was true with one
pass per tick and is false since T19.F04. The user decided on 2026-11-01 that
the step clock of a stateful node is heritable (T32.F03).

## 1. Verified facts

- The pre-F06 loop ran up to 15 passes per visit in Gauss-Seidel order: a
  node read lower-index nodes from the current pass and itself or
  higher-index nodes from the previous pass; `prev_outputs` was zeroed at
  every visit; stateful `node_state` was committed on every pass; and
  convergence was measured over every node, disconnected ones included
  (`1709452e7^`, `runtime/cgp/execute.rs:119-229`, `sources.rs:7-50`).
- Relaxation was introduced on 2026-02-20 (`d01ef9e8b`), when a node ran
  once per tick.
- T11.F06's gate reading: the graph counter fell from 2.998575 to 0.999541
  per creature-tick with every other counter identical (F06 spec, line 279).
- "Persistent state advances once per world tick" entered as contract
  property 3 in the assistant-written T11 track extraction (`2ff050c33`,
  2026-09-05), not as a user ruling.
- R2 (user, 2026-09-21): live internal state, no tick-start snapshot.
  T19.F02 removed F06's freeze and made the clock per visit.
- Every pass runs the chain from the entry (`v3-mesh-execution-spec.md`,
  line 79). The temporal fixtures E1 and E2 set `max_actions_per_turn = 1`
  to avoid the re-dispatch (`tests/temporal_fixtures.rs:39-41, 575-584`).
- T30.F17 gate: 5.421632 graph visits and 5.468533 mesh hops over 2.690461
  passes per creature-tick.
- Memory fades once per tick (`advance_shared_memory`,
  `simulation/tick.rs:59-71`), called from Phase 0 and again from the
  neighborhood battery (`neighborhood/battery.rs:340-341`).
- Stateful nodes are rare: `creatures_with_stateful_node` is 0, 0 and 1 in
  the three T30.F17 gate seeds; the T14.F05 goal readings had 2 to 7 percent.

## 2. The three answers

1. **Right to abandon.** With delay semantics for back edges a visit is a
   DAG; one ordered evaluation is exact. The old minimum of three passes
   (two stable passes plus one) was overhead.
2. **Half the right problem.** F05's D1 diagnosis attributes the first-tick
   burst to "an artificial zero baseline"; zero is the true birth state, and
   the burst came from the integrator stepping on every pass. D3 was the
   discarded output history. The surviving fix (persist outputs, step once
   per evaluation) is close to minimal. The tick-start freeze was the extra
   half, on a premise the user had not chosen.
3. **Relaxation could stay only as a settle.** Instant backward edges fix D1
   and D2 with operator state frozen during the loop but not D3 (a gain-one
   `Add` self-loop climbs to the cap), keep a runtime epsilon and cap, and
   lose the delay analog. Within-tick iteration now exists at mesh level:
   a node may route to itself on committed state, bounded by the per-pass
   hop cap and paid through the hop ramp (T19.F02).

## 3. Findings

- **P1, to the user: the stateful clock follows the action count.** A
  `DecayIntegrator(0.5)` remembering "food east" keeps 25 percent after one
  tick in a creature that committed one action (two passes) and 6 percent
  in one that committed three (four passes). An `Oscillator(0.25)` cycles
  every four visits: once per tick when busy, once per two ticks when quiet.
  The gene is tuned by selection but its effect depends on something else,
  which selection reads as noise. Whether this is why stateful nodes are
  rare is a hypothesis, unmeasured. Decision: T32.F03, below.
- **P2, T32.F02:** memory adds on every dispatch but fades once per tick, so
  a constant writer `w` settles near `n·w/(1−r)` with `n` the pass count. The
  fade clock is the F02 spec's explicit choice. The brain's tick boundary is
  a hand-kept pair (`begin_tick` plus `advance_shared_memory`) duplicated in
  Phase 0 and the battery; F02 folds it into one owner operation. Its
  retirement list also misses `neighborhood/{steering,mesh_execution,operators}.rs`,
  `v3-lab/src/readings.rs:343`, `v3-telemetry/src/trace.rs:275`, fixture C2
  and `tests/baseline_worlds.rs`.
- **P2, fixed the same day (`de3ea1432`):** the graph reference's effect
  rules were stale (`slot < 12`, a retired `RouterOutput`, no sanitizing,
  "Per-tick memory"), and the backpropagation note overclaimed on the
  eligibility trace, the prediction target and the settle.
- **P3:** relaxation-era names in live code (`graph_relax_iters`,
  `resolve_source_post_convergence`, the `effects.rs` header, a one-element
  `passes` trace vector) against the no-backward-compatibility rule; rename
  at the next touch.
- **Step-back:** each brain substrate chose its own clock: operator state per
  visit, votes per pass, eligibility traces add per visit and decay per
  tick, the bus adds per dispatch (T32.F01), memory adds per dispatch and
  fades per tick (T32.F02). One table in the mesh execution spec giving each
  substrate's step unit and reset point would stop the per-feature
  re-decision; T32.F03 settles stateful operators and leaves traces open.

## 4. The decision

Put to the user on 2026-11-01 as "does a pass count as brain time for
stateful nodes?" with three options: tick time (step on the first visit of a
tick; later visits read the stepped value, no snapshot), keep today (per
visit, accept the confound), or heritable (a gene per node picks). The user
chose "Let's make it heritable." The max-flexibility rule points the same
way; the natural analog is that membrane time constants belong to the cell.
Going back to one action per tick was not an option: multi-action ticks are
required.

## Sources

- The Codex Sol and Claude reports on the `adhoc-plan` brief are not
  committed (scratch output); their verified findings are sections 1 to 3
  above. The T32.F03 row that followed was reviewed by
  `codex-review track-design`, round 3 of
  [`t32-design-review.md`](../progress/readings/t32-design-review.md).
- T11.F05 and T11.F06 specs (`docs/archive/program-1/specs/roadmap/`).
- T19.F02 spec (`docs/archive/program-1/specs/roadmap/t19-f02-live-internal-state-and-legal-cycles.md`).
- [Mesh action-selection review, 2026-09-20](mesh-action-selection-review-2026-09-20.md),
  sections 0, 1.5, 2.4 and 7.2.
- [Additive sink writes note](additive-sink-writes-research-2026-11-01.md) and
  [backpropagation note](backpropagation-and-local-credit-research-2026-11-01.md).
- T30.F17 gate summary (`docs/progress/features/t30-f17.json`).
