# Process Retro Contract

How a process retro runs. When one is due and what it is for is the
[Process retro](workflow.md#process-retro) section of the workflow; why it
has this shape is the 2026-11-04 entries in
[`workflow-history.md`](workflow-history.md). Only the retro session reads
this file, so feature runs carry none of it.

## Run

Open a new session in the main checkout on a clean `main`, Opus 5.5
at effort `high`, and paste:

```text
Run the process retro in docs/retro.md over every feature make retro-due lists. Write one record under docs/progress/retros/ and commit only that file. Change nothing else. Done means the record is committed and git status on main is clean.
```

Executing it authorizes that one commit and nothing else.

## Inputs

In this order:

1. `make retro-digest FEATURE=<id>` again for each listed feature, since a
   closure digest misses the closing turns; a refresh keeps the sessions
   whose transcripts are gone and marks the digest incomplete. Then
   `make retro-aggregate`. It leads with the outcome signals: the
   orchestrator's timeline (spawns, messages, questions to the user and their
   answers, hand-backs, the user's own words), later commits that name a
   feature, and the specs' `Cost:` notes. Then navigation (tool calls before
   the first edit, where an edit is an Edit or Write call or an in-place shell
   edit), sessions and totals by role, recurring commands and sequences,
   polling loops, model mismatches, hook blocks, tool errors, re-reads, and
   every steering file with its size, when the harness loads it, and the
   tool calls that name it. A path reference is not a proven load. Each
   signal carries the record it was first seen at; one the source does not
   record reads `n/a`, never zero. Codex rollouts yield no timeline: for a
   Codex-run feature, read its orchestrator rollout at the locator given.
2. The primary sources, read whole because they are short: the briefs behind
   the timeline's spawns and the reports behind its hand-backs, through
   `node scripts/retro-digest.mjs show <file:line> --full`; each readings
   file's findings and dispositions; the specs' `Exception:` and `Deferred:`
   notes; the previous retro record.
3. The guardrails that already exist, before any check is proposed: the
   `check` and `check-docs` targets in `Makefile`, the hooks in
   `.claude/settings.json`, `scripts/roadmap-check.mjs`,
   `scripts/architecture-check.mjs` and the implementer gates.
4. Other transcript records only at the locators the aggregate or a digest
   names, previewed with `show <file:line> --around N` and opened with
   `--full`. Never read a whole transcript: one run is several megabytes of
   JSONL.

## Escapes

 For every defect the covered runs record (a review finding, a
spec-owner ruling on a deviation, a benchmark result outside its
predeclaration, a user correction, a later fix commit), name the earliest stage
that could have caught it (a check, the spec challenge, the implementer's
self-review, a lens) and why that stage did not.

## Look for

Each candidate with its evidence:

- Automated checks, when a defect was caught late or by a person. A check that
  exists but is unwired, skipped or broken is the finding, not a new one. A
  mechanical rule (a pattern, a file location, a spec line the diff
  contradicts) becomes a check in the cheapest existing guardrail, never prose.
- Review standards, when a lens missed what a later stage caught, or raised
  findings the spec owners keep dropping. This repository's coding standards
  are the lens templates in [`docs/review-prompts/`](review-prompts/) and the
  lens skills; a judgment rule lands there. A template rule that never
  produced an adopted finding is a removal candidate.
- Steering files, when one is large or loaded often. `AGENTS.md`,
  `docs/workflow.md`, the agent definitions and the skill descriptions reach the agents
  under the most context pressure; a reviewer reads a diff with the least.
  Move a rule from implementer- or orchestrator-facing text to a lens
  template or a check, and replace text with a pointer.
- Navigation, when an agent made many calls before its first edit, read files
  it never used, or hunted for what its brief or the orchestrator already
  knew: a pointer in the file it was already reading, or the fact in the brief.
- Information access, when an agent asked the user, guessed or stalled for
  something it could not see: the owner of a running process, a host's
  state, a report, a log. Propose the read-only access or script that shows it.
- Roles and handoffs, when the timeline shows a stood-down agent, a pass that
  changed nothing, repeated escalations on one spec section, or a model or
  effort that differs from the role table.
- Tool economy, when a command, sequence or polling loop recurs across
  sessions or features, or every command carries the same boilerplate.
- No-ops: an instruction that changed no behavior in the covered runs, or that
  agents routinely worked around.
- Follow-through: for each change adopted from the previous retro, whether
  its signal moved.

## Output

 The record follows
[`docs/progress/retros/README.md`](progress/retros/README.md). Proposals are
ranked by severity: a defect that escaped a stage, then a user intervention,
blocker or wasted agent, then recurring friction, then cost in tokens, turns or
tool calls. Agent-facing text a proposal adds is a pointer where a pointer
will do, and a line for `AGENTS.md` follows
`.agents/skills/agents-md/SKILL.md`. The retro applies none of them: the user chooses, and
each adopted change lands by its own route, a workflow or template edit in a
commit of its own with a dated entry in `docs/workflow-history.md`, code as a
roadmap row through [Change the roadmap](workflow.md#change-the-roadmap).
