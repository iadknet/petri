# Workflow history and rationale

Historical and non-executable. The live contract is
[`docs/workflow.md`](workflow.md) and its
[Codex adapter](workflow-codex.md); where this file and those disagree, they
win.

## Why this shape

Codex adaptation research, 2026-09-04; local CLI `0.153.0` and the current
desktop session's exposed tool schemas:

- **Extend the shared workflow with native subagents and Git (selected).**
  The desktop tools expose the exact requested models, explicit model/effort
  overrides with fresh context, and persistent follow-up messaging. Official
  [subagent guidance](https://learn.chatgpt.com/docs/agent-configuration/subagents)
  supports explicit delegation and model selection. The adapter keeps role
  instructions in this file instead of adding duplicated agent configurations.
- **Codex-managed worktrees (credible alternative).** Official
  [worktree guidance](https://learn.chatgpt.com/docs/environments/git-worktrees)
  describes app-owned worktrees and Handoff. Manual Git worktrees fit this
  project's requested main-rooted, merge-and-delete lifecycle and existing
  ignored directory; app-managed worktrees remain useful for other tasks.
- **Custom CLI runner or hook port (not selected).** This would add orchestration
  and maintenance to a repository that already has checks and a single workflow.
  The tradeoff is explicit orchestrator enforcement instead of Claude's stop
  hook. This is not claimed to provide equivalent automatic enforcement.

No cost or quality equivalence with Claude is established. A complete Codex
feature run remains the end-to-end validation: verify model selection, advisor
round trips, retained implementer context, checks, fast-forward, and cleanup.
The workflow edit itself does not run a feature or benchmark the models.

Research date 2026-09-04, Claude Code 2.1.260.

- Opus 5 executor with a Fable 5.1 advisor is the most accurate configuration
  Anthropic reports measuring, and the advisor is consulted at decision points
  rather than every turn.
  [Cost and intelligence](https://platform.claude.com/docs/en/about-claude/models/optimizing-for-cost-and-intelligence),
  [advisor](https://code.claude.com/docs/en/advisor).
- Trial, 2026-09-04 to 2026-09-06, at the user's direction: the implementer
  ran Sonnet 5 with an Opus 5 advisor, a deliberate deviation from the
  configuration the bullet above cites. On 2026-09-06 the user ended the trial
  and set the role table above to the cited configuration: Fable 5.1 `high`
  orchestrator, Opus 5 implementer, Fable 5.1 advisor with `medium` effort
  intended. The advisor tool exposes no effort setting, so the advisor runs at
  its default; the `medium` intent is documentation only. Feature specs closed
  during the trial keep their cost records for comparison.
- The same page says an orchestrator pays off only for fan-out or work beyond
  one context window, and a feature is one dependent chain. The orchestrator
  here is not a cost play: it buys context isolation, an implementer that
  survives remediation passes via `SendMessage`, a fresh-context reviewer, and a
  deterministic gate the implementer cannot talk its way past.
  [Subagents](https://code.claude.com/docs/en/sub-agents),
  [hooks](https://code.claude.com/docs/en/hooks).
- `/goal` re-evaluates a completion condition after every turn with a small
  model that reads only the transcript, which is why the condition names
  observable end states. [Goal](https://code.claude.com/docs/en/goal).
- Worktree creation, entry, isolation enforcement, and removal are Claude Code
  primitives. [Worktrees](https://code.claude.com/docs/en/worktrees).
- The three deterministic quality checks added on 2026-09-04: cargo-mutants is
  the only maintained Rust mutation tool, is absent from aqua's standard
  registry and ships no arm64 macOS binary, so `aqua-registry.yaml` builds it
  with `cargo install --locked` under `aqua-policy.yaml`. A feature diff yields
  tens to a few hundred mutants, so mutation generation is diff-scoped. The
  measured `mutants` build profile accelerates repeated tests; intermediate
  remediation can reuse results, and closure always requires a fresh run.
  Mutation score is a weak signal that agents game, so the check is survivor
  triage. PostToolUse hooks cannot block, so the compile hook reports (exit 2)
  rather than gates. proptest covers pure invariants where example tests only
  pin one case.

Rejected: agent teams (experimental; a named subagent becomes a teammate, which
breaks resuming the same implementer); dynamic workflows (built for large
fan-out with no mid-run user input); running the orchestrator from a custom
agent definition (its body would replace the Claude Code system prompt);
third-party advisor plugins (they predate the shipped advisor tool and lack
transcript access).

## History

On 2026-09-06, the user adopted the T11.F07 role allocation as the canonical
Codex workflow for every roadmap feature: a `medium` orchestrator with a
persistent `xhigh` spec owner. Historical feature specs retain their trial
records. Adoption does not establish measured cost savings or quality
equivalence with other role allocations.

Later that day, the user combined spec ownership and implementation advice
in the same persistent `xhigh` agent. Compared with retaining a separate
advisor, this preserves requirement context and reduces handoffs; the fresh
final reviewer remains separate to challenge shared blind spots. This follows
[OpenAI's guidance](https://openai.com/business/guides-and-resources/a-practical-guide-to-building-ai-agents/)
to justify additional agents against their coordination overhead. Net cost
savings remain unmeasured, since consultations now use `xhigh` rather than `high`.

On 2026-09-07, the user reduced the Codex orchestrator to `low`, the
persistent spec owner and advisor to `high`, and the fresh final reviewer
to `medium`. The implementer remains at `low`; all four roles use Astra.

On 2026-09-09, after measuring 48 Claude sessions with an offline transcript
analyzer, the user cut the context each reader carries. 88% of measured spend
was context re-sent every turn (51% cache read, 37% cache write) against 12%
generation, and the largest repeated payload was the feature spec: 26 specs
averaging 36 KB against a 1.8 KB template, of which the two evidence sections
were 54% of all spec bytes. Three changes followed. This file and
`docs/workflow-codex.md` were split out of `docs/workflow.md`, which had been
read whole about 25 times, so a Claude session no longer loads the Codex
adapter and a Codex session no longer loads the Claude-only rationale. Measured
evidence moved out of specs into `docs/progress/readings/`, leaving the
predeclaration, the verdict, and every user decision in the spec. Briefs now
name the spec sections a pass needs instead of only its path.

Two corrections were folded into that change. The Claude rule requiring one
persistent implementer continued with `SendMessage` was retired: `SendMessage`
is not exposed in the current desktop client, so remediation passes had already
been running on fresh agents, and the contract now states two staged briefs per
feature. The bullets above that cite `SendMessage` as a reason for the
orchestrator, and the rejection of agent teams for breaking implementer
resumption, are the original 2026-09-04 rationale and are retained as written
rather than edited. The Codex adapter is unaffected: it has `followup_task` and
`send_message` and keeps one persistent implementer. Separately, the
orchestrator effort set to `high` on 2026-09-06 (recorded above) was lowered to
`medium`, and the implementer from `high` to `medium`: sessions run at `xhigh`
or `max` were 16% of the sample and 40% of orchestrator spend, and the
implementer accounted for the largest single share of subagent cost. Both are
one-line reversals if the next measurement window does not support them.

The 2026-09-05 spec Verification cap and reviewer spot-check were recorded as
decisions at the time but never reached the contract; only the one-goal-run
rule from that policy landed. Both are written into the contract by this change.

On 2026-09-12, the user changed the Codex orchestrator to Sol at `medium` and
all three Astra subagent roles to `xhigh`.

Later on 2026-09-12, the user isolated the two long-running mechanical closure
checks from the feature implementer and orchestrator. A Terra `high` benchmark
specialist now owns the gate and goal baseline runs and their records; a Sol
`medium` mutation specialist owns the fresh mutation gate, survivor triage, and
test-only remediation. They run sequentially and cannot weaken thresholds,
replace baselines, or edit production code. Production remediation remains with
the persistent Astra `xhigh` implementer and returns through fresh review before
the affected final checks run again.

The user then made the equivalent split for Claude. A Sonnet 5 benchmark
specialist owns the gate and goal baseline runs and their records, and a separate
Opus 5 `medium` mutation specialist owns the fresh mutation gate, survivor
triage, and test-only remediation. Production remediation remains with a fresh
Opus 5 `medium` roadmap implementer. The two mechanical specialists use narrow
briefs and run sequentially without competing workloads.

On 2026-09-13, the user moved the Claude orchestrator from Fable 5.1 to Opus 5
at `medium` and added a persistent Fable 5.1 `high` spec owner
(`.claude/agents/roadmap-spec-owner.md`), the Claude equivalent of the Codex
role adopted on 2026-09-06. The observation behind it: most orchestrator turns
are bookkeeping — briefs, verification of reports, commits, status edits, the
merge — and the frontier model was paying for context on every one of them,
while the work that needs it is the Plan step and the requirement decisions
during implementation. Those now live in the spec owner, spawned in the
foreground for the Plan step and resumed with `SendMessage` for escalations, so
the planning inputs (roughly 60–100k tokens of track, dependency, and code
reading in earlier sessions) no longer enter the orchestrator context at all.
The orchestrator's "do not consult the advisor" rule stands; the spec owner is
its Fable channel, so there is one escalation path rather than two. The fresh
Fable `high` reviewer is unchanged and is never the spec owner.

This was possible because `SendMessage` is exposed in the current desktop
client (it was absent on 2026-09-04, which is why the persistent implementer
rule was retired on 2026-09-09). The implementer stays fresh per pass on the
measured cost rationale — first launches carried ~300k tokens against 89–142k
for later ones — and the contract now says so instead of citing the tool. A
fallback to a fresh spec owner per escalation is written into the contract for
builds where the tool is missing again. Two figures from the 2026-09-07 research
temper the expectation: at API rates a Fable→Opus swap on a cache-read-dominated
session saves about 17% because Fable cache reads are priced at 0.025× base, so
the saving is mostly plan-side (Fable bills to credits) plus the removed Plan
context; it is a one-line reversal if the next measurement window does not show
it.

On 2026-09-22, the user moved every Opus 5 role (orchestrator, implementer,
mutation specialist) to Opus 5.5 at the same efforts. The agent files already
select `model: opus`, which resolves to the newest Opus, so only the contract
text changed.

Also on 2026-09-22, the user asked for Codex to challenge Claude specs
iteratively and adversarially before they are finalized, and to perform the
final code review. The Claude spec owner now runs up to three fresh Codex Astra
`xhigh` challenge rounds, answering each blocking finding with an edit or a
rebuttal, and the Fable reviewer is replaced by a fresh read-only Codex Astra
`xhigh` job that uses `.claude/agents/roadmap-reviewer.md` as its checklist.
The reason is a reviewer from a different model family, so the spec owner's
blind spots are not shared by its critic. Codex runs through the
`openai-codex` plugin's companion script as background `task` jobs; its review
slash commands were not used because they review git diffs with a generic
attack surface and cannot be model-invoked. Each round is a fresh thread
because `--resume-last` picks the latest job in the session and carries stale
context. A smoke test on 2026-09-22 confirmed that a job started with `--cwd`
on a `.claude/worktrees/` path is scoped to that worktree and that
`gpt-6-astra` passes through the plugin unchanged. Codex runs keep their single
readiness review, since their spec owner is already Astra.

On 2026-09-24, the user moved every Codex review from Astra `xhigh` to Astra
`high`: the Claude spec challenge rounds, the Claude final review, and the
Codex adapter's fresh-context reviewer. The Codex adapter's spec owner and
implementer stay at `xhigh`; they write and remediate rather than review.

On 2026-09-28, after reverting the first T20.F09 execution and the T21 draft
(`a26c1cf0`), the user added T22, a capability lab that evolves real genomes on
small fixed arenas under the production mutation engine with lab selection
([research note](strategy/capability-assay-research-2026-09-28.md)), and made
three contract decisions. Lab features skip the gate and goal benchmark
profiles when their diff is confined to `crates/v3-lab`, the manifest, lock
and `Makefile` entries that register it, its tests and documentation: the profiles measure simulation trajectories the lab does not
touch, and the goal profile alone costs eleven minutes per closure. The lab is
the framework of record for capability, discovery and reachability questions,
so the restarted T20.F09 depends on T22.F01 and no new one-off assay module is
added inside `v3-core`. And a telemetry commit rule now covers every output:
the first T20.F09 recording wrote a 534 MB raw file by serializing internal
evaluation structures, so commands commit only the minimum summary that
regenerates their report, cap their raw archives themselves, and never write
per-tick traces without a predeclared size projection.

On 2026-09-29 the T21 observability track was redrafted from the user's
requirements and the code
([research note](strategy/run-observability-research-2026-09-29.md)) after the
2026-09-27 revert removed the first draft. The user's decision of 2026-09-26
stands: the track skips the benchmark profiles and the mutation gate, because
it adds no mechanism and the goal profile and a mutation run together cost
more than the features they would guard. Unlike the lab exemption this one
cannot be keyed to a diff scope, since export is wired into the production
binaries, so it is keyed to the track and conditioned on a reviewed
no-behavior-change claim. Three cheap checks replace the gates: a
telemetry-neutrality test inside `make check`, a comparison with a build of
the parent commit when the diff touches the simulation's hot path, and a
paired overhead check against a reference build of the same commit with
T21's work compiled out. The parent comparison and the reference build were
added after a Codex Astra review the same day pointed out that comparing
telemetry off and on in one binary cannot see a cost that lands on both
paths, and that ratios recorded at earlier closures stop being true when
another track changes simulation cost. Routine checks are capped at 5 minutes
of measured time. Proving the user's 5%
ceiling costs many paired runs, so the user relaxed it the same day: every
T21 closure before T21.F05 closes is held to a 25% interim ceiling, and
T21.F05 sets the default configuration's ceiling from measured cost, with 5%
as the target. The goal command templates now make the benchmark and mutation
delegations conditional on the Benchmark gate's exemptions.
The feature spec template gained a Telemetry section the same day, accepting
`Not applicable`, so a mechanism or counter ships with its exported signals.

On 2026-10-01 the user extended the observability exemption to T23, the
behavior and cognition readings track. Like T21 it adds no mechanism and only
observes the simulation, so its features skip the benchmark profiles and the
mutation gate under the same reviewed no-behavior-change claim, and the same
three track checks stand in; T23's additions sit behind the reference build's
switch with T21's.

On 2026-10-07 the user ruled that telemetry checks use the existing
production `petri-telemetry` stack, the one that captures every run, instead
of temporary scratch stacks. The dashboards and overhead checks now start it
as `make telemetry-up` does when it is down, never stop it, and isolate their
data by the run IDs they create; the overhead check lost its stopped-stack
and idle-stack states and T21.F05's one-time qualify mode, and measures one
state, the stack up for both sides of every pair. `scripts/telemetry-scratch.sh`
and T21.F01's destructive `scripts/telemetry-verify` (with `telemetry/verify/`)
were deleted at the user's direction the same day; its record stays in
`docs/progress/readings/t21-f01.md`.

On 2026-10-10 the user ruled that `make check` is too expensive to repeat:
T16.F02's run executed it about seven times (every implementer pass at the
orchestrator's request, the closure run, and once more on `main` after a
fast-forward that had left the tree identical to the tested commit). It now
runs once per feature at Close; passes use `cargo check`, `cargo fmt --check`,
crate tests and clippy, docs-only follow-ups use `make check-docs`, and a
rebase reruns it only when `main` gained code.

On 2026-10-12, after the program 1 roadmap reset, the user ruled that the
expensive checks run only where their result could change a decision. Every
feature had paid for a goal-profile run and a mutation gate, including
documentation, frontend and telemetry work that could not change a simulation
trajectory. Each spec now declares a Verification Plan: benchmark profiles
(`none`, `gate`, `gate + goal`, or `gate + goal-long`) and the mutation gate
(`run` or `not run`), each with a reason, checked by the reviewer against the
diff. The lab, user and observability exemptions folded into that table. The
same day added the long goal profile, the goal worlds at 40,000 ticks in their
own series: long live runs had shown barrier avoidance, recovery from early
troughs and memory use that a 2,000-tick reading could not see, and the user
chose to keep 2,000 ticks as the ordinary goal horizon rather than pay an hour
or more per closure. A timing pass the same day found `make check` at about
15 minutes on a loaded host, a third of it three recruitment-paths experiment
pins that ran twice and were re-pinned by most features; the user moved them to
an opt-in slow tier (`make rust-test-slow`) that the Verification Plan declares.
A per-test pass then moved six lab end-to-end tests (about 108 s of serial time)
into the same tier; the v3-cli suite has no dominant test, so it stayed.

On 2026-10-22 the user added [`docs/architecture.md`](architecture.md), the
desired architecture with a Gaps section that reconciles it against the code.
Redesigning sensor wiring (T25.F11, F12) and heredity (T29) had found one
concept built by three routes with three rule sets, and the T25 premise that a
sensor arrives as a group never reaching the most common path: specs had been
checked only against earlier specs and notes, never against a picture of the
intended system. Plans now cite the file and change it when they move a
boundary, the design challenge and the design lens check against it, and
closure deletes the gaps a feature closed. The user-level review skills
already read any architecture document `AGENTS.md` points to, so they needed
no edit. Three review rounds the same day each added owners, rules and rows;
a fourth, aimed at simplicity, found the result heavier than the evidence
supported, and the user trimmed it: five sections and about twelve owners
instead of a 35-row table, a dependency order with five named prohibitions
instead of a 26-arrow allowlist, feature detail moved to the rows that
implement it, T30 cut from ten rows to six, and the roadmap-check citation
rule, the track Architecture notes and the paperwork-based review grading
removed. A spec now writes one Architecture paragraph, and the design lens
reports only coupling a diff introduces or widens.

Later that day the user added two guards after asking what still slips
through. Mess inside one domain (three mutation routes wiring sensors by
three rule sets, with no bad import) is met by owner-held rules: the
architecture's rule 1 makes compound changes complete owner operations,
the spec's Architecture paragraph names each shared rule's owner and every
path that applies or interprets it, and T25.F11, F12 and T29.F01 carry
conformance tests over the operator catalogs. Requirements the user stated
in conversation but nobody recorded (the T25 intent audit's T3, T5, T6,
T12) are met by an Intent section in the track design review: the same
Codex job reconciles an export of the planning conversations against the
rows and design notes, and feature readiness reviews check the spec keeps
the source-quoted requirements. Both were challenged by Codex Astra before
adoption, which folded a proposed second job into the existing one and
dropped a proposed grep inventory.

The same day the user removed the mutation gate from the workflow after an
audit of its record, ahead of heavy refactoring it would have slowed: about 100
recorded runs (roughly 36 hours of wall time, agent triage unmeasured)
escalated no production defect, and the 84 survivor-kill commits added about
10,000 test lines, 41% of them in bench and lab code that never ships. Of the
364 test functions they added, 283 were never touched again and the rest were
edited or deleted by intentional redesigns; bugs still landed in gated code,
since mutants check tests against code as written, not against the spec.
Google's published use (Petrović et al., ICSE 2021 and TSE 2021) surfaces a few
survivors per change in review rather than resolving all of them. The mutation
specialist role and the spec's mutation line are gone; `make rust-mutants` and
`make rust-mutants-ci` stay for runs the user asks for.

On 2026-10-25 the user made every Codex review prompt fixed text. Requesters
had been leaking their own assumptions into the reviews meant to challenge
them. Of 13 hand-written briefs still on disk, 7 did so: four final-review
briefs excused a failing test in advance ("Known state, not a finding by
itself"), and three T27.F03 challenge briefs fenced off decisions the spec
owner itself asserted ("Fixed by the user, not open to reopen"). LLM judges
shift with framing (Hwang et al., arXiv 2601.13537) and with context hints,
and a "disregard this" warning did not remove the effect (Kapetanovic et al.,
arXiv 2608.25869), so the fix keeps that text out of the prompt instead of
warning against it. `scripts/codex-review` renders briefs from
`docs/review-prompts/`, and requesters fill only validated target slots. The
lens skills no longer let a caller's brief override their scope. Ad hoc reviews
take a `--user-focus` slot for focus the user asked for in their own words.
The intent review's conversation export is still the planner's selection.
The same review tightened the wording. Of about 640 spec-challenge findings
with a recorded disposition, the spec owners acted on 623, and 58% were
labelled `blocking` with no definition. `blocking` now means the skill's P1, the
verdict is derived from the findings, each finding is tagged `[verified]` or
`[plausible]`, and an empty report is valid. Codex's built-in review rubric was
not adopted: it excludes intentional changes and unstated intent, the findings
this workflow exists to produce.
Against review-driven over-engineering: spec owners had adopted 239 of 247
advisory findings, against the 7–36% of LLM review comments human developers
accept, and the 14 T25–T27 specs grew 22% after their plan commits. An advisory
finding is now dropped unless it costs nothing, as Google's optional "Nit:"
comments are, and an adoption that adds a requirement, test or mechanism names
the failure it prevents. Reviewers name that failure for any fix that adds one,
and readiness rounds report fixes larger than their findings as over-fixes.
Those brakes target added capability, not refactoring: Fowler's Yagni excludes
work that makes software easier to change. Since T25.F05 the refactor audits
placed 62 refactors inside features but kept 10 accepted workarounds, six with
no marker, four of them called "a convention" or "the design". Adding a death
cause still takes hand edits in three places; T26.F02 and T27.F03 both accepted
that, and no row pays for it. A refactor that removes a deficiency in touched code
is now adopted when it names that deficiency. Every audit row is a classed
deficiency. An `accept` names the row or debt that pays it, and the same
deficiency cannot be accepted twice. A deficiency found mid-build goes to the
spec owner instead of becoming a silent workaround.
Independent Astra and Fable reviews of these changes, run from the fixed
templates, found the workflow repeating its own rule. Each final-review lens was
defined in three places: the Review section, `.claude/agents/roadmap-reviewer.md`
and the new templates, and they had already drifted twice. The lens checklists
now live only in the templates. The agent file is gone, and the workflow
sections keep who runs a review and what its findings mean. The same reviews
also led to these fixes: earlier rounds' reports are checked for feature and
round, the roadmap design review requires its intent export, a reviewer may not
write output through a symlink, and round 2 attacks the spec before reading the
spec owner's rebuttals. The design lens no longer downgrades forbidden coupling
on its own when the spec explains it and names a paying row. The user removed
that exemption, inherited from 6a1987d0, because it let the author set the
severity before the review. The reviewer reports such coupling as P1, and the
exception is judged at triage.

On 2026-11-04 the user added a process retro, after Matt Pocock's `retro`
skill, which proposes changes to an agent's environment rather than its
code. Nothing in the workflow had read how its own agents worked: the Cost
record counts spend, and reviewers read diffs, not transcripts. The user
asked that the retro read every subagent transcript and look for workflow,
skill, agent and script changes, above all tool calls that agents keep
repeating and a deterministic script could absorb. A first pass over the
T33.F01 and T33.F02 runs (26 sessions, about 100M context tokens once split
assistant entries are counted once) found 405 commands carrying `cd` or
`PATH` boilerplate, 64 hand-written polling loops, 42 worktree-isolation
refusals spread over every role, and a benchmark specialist reaching for a
Monitor tool it lacked. Transcripts are megabytes each, so a script reduces
them first (`scripts/retro-digest.mjs`) and the retro opens records only at
the locators it names. A retro per feature would read noise and cost a session
each time, and tracks run concurrently and stall, so a track end is no clock.
The user chose a count instead: a retro is due once six features have closed
since the last one. The count is derived from closure commits and the
records' `Covers:` lines rather than stored, as the next-feature rule is, so
concurrent Claude and Codex closures cannot race on it. The retro proposes and
applies nothing; the user decides, and adopted changes land by their usual
routes. A Codex Sol design review before adoption found seven defects in the
draft, all fixed: the digest now enforces the telemetry rule's byte cap, counts
recurrence on one path, gives every signal a locator, keeps sessions whose
transcripts have gone, reports signals Codex does not record as unavailable
rather than zero, and admits a Codex session by its goal prompt or review
heading, its checkout and its parent thread instead of by a mention of the
feature or a seven-day window.

The same day the user found the adopted retro too focused on token
efficiency: it kept Pocock's tool-economy and no-ops passes, ranked proposals
by expected saving, and read metrics rather than the sessions themselves. It
now follows the rest of his skill. Proposals rank by severity (an escaped
defect, then a user intervention, blocker or wasted agent, then friction, then
cost). Every recorded defect is traced to the earliest stage that could have
caught it. Existing checks are read before a new one is proposed. The lens
templates are this repository's coding standards, and a rule moves there from
the text read by agents under the most context pressure. Navigation and
information access are passes of their own. The digest gained the
orchestrator's timeline of spawns, messages, questions to the user,
hand-backs and the user's own words, plus calls before the first edit and
the tool calls that name a steering file. The aggregate adds later commits
that name a feature, the specs' Cost notes and the size of every steering file
with when the harness loads it. On T33.F01 and T33.F02 the new signals showed
`docs/workflow.md`, then over 900 lines, named in 63 tool calls by 13 of 26
sessions, four spec-owner escalations, two questions to the user, and a
benchmark specialist stood down after its replacement started. Because every
orchestrator reads the workflow, the retro method moved to
[`docs/retro.md`](retro.md), which only the retro session reads; the
workflow keeps the trigger and a pointer. A Codex Sol design review of the
redesign found that `show` clipped the briefs the retro must read whole, that
a refresh dropped a lost orchestrator's timeline, that the timeline cap and
the missing Codex timeline were silent, that a path reference was counted as
a load, and that shell edits did not end the navigation count; all six were
fixed, and the digest cap rose to 128 KB once locators made an ordinary run
outgrow 64 KB.

The same day the user asked for a DRY review. The code-health lens reported
duplication inside a diff, but nothing caught a feature rewriting what an
earlier feature had written elsewhere. A trial over the 180,000 lines under
`crates/*/src` compared four tools. similarity-rs 0.5.0 compares functions only
within one file, and its cross-file overlap mode ran past ten minutes. jscpd
5.4.2's token scan took 0.17 s and found 149 clones, 54 across files and 20 of
those in production code, most of them real: two hand-kept matches over every
VM instruction, a stats struct mirrored in the server, the traced and untraced
runtimes, two assays' shared setup. Its syntax-tree mode mostly matched idiom
(enum key matches, `Default` impls). Its semantic mode, a local embedding
model, took five minutes and found 404 cross-file pairs, a few real ones the
token scan missed among much idiom. So `make check` and the implementer's
completion gate now run the token scan as a ratchet over a baseline of the
existing clones (`scripts/clone-check`, jscpd pinned through aqua): only a new
clone fails, and one kept on purpose needs a spec `Decision:` and a baseline
commit of its own. Reinvention without copied text is the code-health lens's:
its template now searches the workspace for an existing equivalent of each
function or type a diff adds. The semantic and overlap modes stay ad hoc
tools, and the duplicates the trial found went to triage as refactor
candidates rather than into this change.

Superseded material is historical and non-executable: the
[2026-09 orchestration design record](archive/agent-orchestration-2026-09.md),
the [archived PRDs](prds/archive/README.md), the
[historical V3 roadmap](archive/v3-program-roadmap.md), the
[program 1 roadmap archive](archive/program-1/README.md), and the
[legacy workflow inventory](archive/legacy-workflow-inventory.md).
