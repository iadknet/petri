# T29 — Heredity

**Status**: In Progress
**Last updated**: 2026-10-29
**Master**: [Program Roadmap](../roadmap.md)

## Goal

Everything a creature inherits is either a gene or a birth payload, built by
one birth transaction: the body is a chromosome of the genome beside the
brain, mutated by the same per-unit law at its own rate and counted in
genome size, and
whether a child receives its parent's memory is itself heritable. Design,
user decisions and review:
[heredity architecture note](../strategy/heredity-architecture-2026-10-22.md).

## Track Success Criteria

- [x] One birth transaction builds every creature, founders and children, from a draft (genome, birth payload, provenance) and one finalization step; learned seeds travel in the payload keyed by learnable identity, never inside the genome type, and every structural edit returns the inheritance mapping finalization applies to them (keep, copy to a new identity naming its source, compose on detach, drop); energy provisioning and its cap run inside finalization; no trait draws its own randomness outside the mutation policies.
- [x] Colour, kin tag, capacity, steal share and give share are body genes in `CreatureGenome`, one genome unit each, mutated at the same per-unit rate as brain units with no gate on brain mutation; `lineage_id` is observation-only provenance; the founder is re-anchored and its supply per birth is unchanged (the shared rate was F02's outcome; F04 gives the body chromosome its own rate, user 2026-10-29).
- [x] Two heritable 16-bit masks decide, slot by slot, which of the parent's memory slots a child starts with: a slot passes when the parent's provisioning bit and the child's uptake bit are both set; the founder sets every bit of both, and the goal readings report both masks' bit frequencies.
- [ ] The body chromosome mutates at its own per-unit rate, one setting for every body gene, apart from the brain's; its default is chosen by a sweep on the goal worlds so capacity, both shares, colour and kin tag move from their founder values within a goal run, every step size unchanged, and the goal readings report body events by gene, capacity and share distributions, distinct colours, the spread of rendered RGB colour against the T29.F03 goal reading, kin-tag diversity and both masks' bit frequencies.

## Executable Features

- [x] **T29.F01 — One Birth Transaction** — Depends on: T25.F12
  - Goal: An egg is a nucleus and its cytoplasm, assembled once: every creature, founder or child, is built by one birth transaction from its genome, a payload of what the parent passes on, and its provenance, with no behavior change.
- [x] **T29.F02 — Body Genes** — Depends on: T29.F01
  - Goal: One genome encodes both the body plan and the nervous system: colour, kin markings, fat reserves and how much a creature gives or takes are genes that cost what any gene costs and mutate as often.
- [x] **T29.F03 — Heritable Memory Inheritance** — Depends on: T29.F02
  - Goal: Maternal effects whose strength is itself heritable: parents evolve which remembered values they pass and children which they take up, so a lineage evolves what a child starts with and what it learns afresh.
- [ ] **T29.F04 — Body Mutation Rate** — Depends on: T29.F03, T30.F17, T30.F19
  - Goal: Loci differ in mutation rate, and a trait built from many loci varies faster than any one of them: the body chromosome mutates at its own per-unit rate, so colour, kin markings, fat reserves and sharing vary as fast as selection can use, whatever the brain's rate.

## Notes for AI Agents

- Pays known debts G4 (F01), G5 (F02) and G6 (F03) in
  [`docs/architecture.md`](../architecture.md). F01 keeps the dispatch
  record a named mutation input; `T30.F02` gives it a narrow query.
- Decisions (user, 2026-10-22): body traits live in the genome under one
  mutation law (multiple choice "Genome, one law"), accepting that capacity
  and the shares mutate about 16 to 18 times less often than today's 0.1 per
  birth; memory inheritance was one 16-bit per-slot mask gene, founder
  all-on (multiple choice "One gene, per-slot mask"), superseded the same
  day by two masks (F03 below); the rows go in a new track rather than
  reopening T26.
- Supersedes T26.F01's criterion that the body is "one record passed as one
  constructor argument and inherited by one call". T26's body rules and
  T26.F02's capacity law are kept. T27.F03's `steal_share` and `give_share`
  become body genes in F02.
- F01 acceptance (2026-10-22, in-domain guard): shared finalization
  assertions run through the founder, unchanged-child and mutated-child
  birth paths, covering inherited learning, per-life initialization and
  energy provisioning and caps; committed and rejected structural edits are
  exercised against the inheritance-mapping contract through the existing
  operator catalogs.
- F01 is behavior-preserving in the T25.F01 shape: any pin that moves is a
  defect. Scope from the note: the coordinator in a creature-birth module,
  called by seeding and delivery with world context; the payload object;
  provenance on the zygote; a learnable identity for every learnable number,
  exposed by T25.F12's learning layout, and an inheritance mapping returned
  by every Graph edit (an unchanged locus keeps its identity, a copy inside
  one genome gets a new identity naming its source, a detach composes
  `scale × pattern + modifier` seeds, a removal drops), so seeds leave
  `CgpGraphBackendDef` without birth repeating graph-edit semantics
  (user, 2026-10-22). The compound mesh edits that copy or remove whole
  backends, mesh copy and attachment and slice cloning and remapping
  (`mutation::topology::structural`), become genome edit operations that
  return their inheritance mappings too; mutation keeps their draws (G4,
  2026-10-26 architecture review). Route composition stays with T30.F05,
  because it calls the VM repair that row moves (G23). Three addresses keep three lifetimes: an occurrence
  (surface and position) is valid for one graph revision, a learnable
  identity while structural correspondence holds, a runtime slot only
  inside one compiled layout; inspectors read resolved views.
  F01 also makes `NodeGenome`'s `input_refs` and `backend_def` private
  (`genome/mod.rs:255-261`), so every write goes through the node's edit
  operations: seeding's bench-only `inject_extended_perception_input`
  (`simulation/seeding.rs:140-158`), which overwrites `input_refs[0]`
  (`FoodHere`, width 1) with `AreaFoodSummary` (width 7), builds its node
  with those declarations and the existing backend through the node's
  construction API instead (mutation's `swap` keeps its same-kind,
  same-width rule), and the whole-backend replacements in
  `mutation::topology::structural` become the edit operations above (user,
  2026-10-27, from a post-closure refactor audit of T25.F11's areas).
  The preservation cases are today's seed behavior: a source change or a
  weight or scale write invalidates a seed; detach falls back to genomic
  values when a seed is absent; topology copies clone whole backends; and
  `apply_gated` rolls back genome and seeds together, so mappings compose
  across committed edits and vanish with a rejected one. Graph edits
  already report their bundle effects (`BundleEdits`, `9b6d452e6` deleted
  the T25.F08 group-edit tallies), and T30.F11 removes the remaining
  added-node scans; F01's edits return their inheritance mappings beside
  those reports;
  finalization builds the child's derived state through the one creature
  constructor T30.F08 left (`7fc60133f` removed the unchanged-genome cache
  reuse; no birth reintroduces it), and owns resets of per-life state,
  heading and the energy cap; `mutate_kin_tag` and
  `mutate_phenotype` randomness moves into mutation policies with today's
  draw order kept. The parent's dispatch record stays a named input to
  mutation.
- F02 predeclares its re-pins: genome format and equality (mutation-effect
  screens and digests include the body), draw streams,
  trajectories, both epochs. The founder grows from 80 to 85 units (F03's
  two masks make 87); each of F02 and F03 re-pins `per_unit_rate` so the
  founder's supply stays 0.485 events per birth, as T25.F02 did, and moves
  the replication-cost and gestation anchors with the founder size. Supply is drawn per chromosome,
  `Binomial(brain units, rate)` and `Binomial(body units, rate)`, so brain
  dispatch is unchanged; a body event picks one body gene uniformly and
  applies today's per-trait step. The `applied_events > 0` gate on colour
  and kin tag is deleted (T26.F01 kept it only to preserve behavior). Kin
  tags then drift about 70 times more slowly; the spec reads `KIN_AFFINITY`
  discrimination beside it.
- F03 (user, 2026-10-22, after the architecture review): both generations
  act, by the flexibility rule. The parent's provisioning mask says which
  slots it passes, the child's uptake mask which it keeps; a slot passes
  when both bits are set. Two body genes, 1 unit each, one bit flip per
  event; the founder sets every bit of both. A provisioning mutation shows
  in the next generation's start, an uptake mutation in the mutant's own.
  Whether T27.F02's signals join the payload under their own masks is
  T27's decision.
- F03 and the config panel's hand-copied defaults (user, 2026-10-29,
  answering "How should T29.F03 treat it?" after the spec challenge's
  step-back, multiple choice "Keep deferral"): "Update the copies by hand
  in F03 with a WORKAROUND(T29.F03) marker. Record your choice as a
  Decision. The real fix stays unpaid and gets proposed as a row at
  closure. Smallest scope."
- F03's plan commit (user, 2026-10-29, answering "All three Codex spec
  rounds are used. The last blocker was only that your 'Keep deferral'
  decision wasn't quoted in the track roadmap, and it now is. How should
  T29.F03 proceed?", multiple choice "Accept as resolved"): "Treat the
  procedural blocker as settled by the track-Notes record. Commit the spec
  now without another round."
- F03's goal severe (user, 2026-10-29, answering "T29.F03's goal run is
  severe: vm_steps +53.6% and pass_cap_hits +56.6% per creature-tick,
  nearly all in Confluence. That is the one world where a cleared
  memory-uptake bit swept (freq 0.676). Wall time is only +1.21% and gate
  is -2.28%, and the mask code adds two coin flips and two 16-slot filters
  per birth. All worlds persist, though Canyon ended at 356 vs the epoch's
  1,624 (minimum 5, one founder clade left). Accept the severe and re-pin
  the gate/goal epochs to T29.F03?", multiple choice "Accept
  (Recommended)"): "Record the spec owner's justification and your
  acceptance. Re-pin the gate and goal epochs to the T29.F03 summaries in
  the closing commit (T29.F02 precedent)."
- F04 (user, 2026-10-29): colour stayed visibly at the founder's after
  T29.F02, because colour and kin tag fell from about 0.39 to about 0.0056
  steps per birth and capacity and both shares from 0.1 to about 0.0056
  (the "Body variation slows" consequence in the heredity note; its "later
  sweep" had no row). Asked whether retuning colour would also fix
  capacity: "I feel like we need a separate body gene mutation rate or
  something?"; then, after the assistant argued that a step large enough to
  make up for 18 times fewer events coarsens capacity's mutations (the
  assistant's range figure, a log width of about 1.4, was wrong: capacity
  spans `[capacity.min, lifecycle.max_energy]`, 50 to 800 by default, about
  2.77, so the matching step is about ±1.06, up to ×2.9 per event): "Yes,
  let's create a row for body rate setting". Supersedes F02's "mutate as
  often" for the body.
  Scope: one config rate for every body gene, beside `per_unit_rate`, so
  supply stays `Binomial(units, rate)` per chromosome with the body's own
  rate; a sweep chooses its default (about 0.1, the capacity and share
  frequency before T29.F02, is a candidate starting point, not a measured
  value; 0.1 still leaves colour and kin tag about four times slower than
  before T29.F02, so the sweep may land higher); the sweep reads rendered
  RGB spread, not only distinct gene arrays. Every step size stays as it is
  (user, 2026-10-29, after the assistant's row had added a colour
  `channel_step` retune: "I didn't think we were making any changes to the
  discreet jump size. We were only talking about making body genome
  mutation rate separate from brain mutation rate", then "Yes, drop the
  color retune"). The spec decides whether the brain rate's
  founder anchor (0.485 events per birth over 87 units) becomes brain-only.
  The mask bits then flip about 18 times as often as T29.F03 measured; the
  spec reads them. Not heritable (assistant proposal: a rate-modifier gene
  tends to evolve toward lower rates and adds a gene for little gain).
  Depends on T30.F17 and T30.F19 like every new mechanism; T30.F19 also
  lets the config panel read the new default instead of copying it.
  [Design review](../progress/readings/t29-f04-design-review.md).
  Verification (assistant proposal): viability first, gate + goal, reading
  the success criterion's body readings beside T29.F02's and T29.F03's.
- Open after T25.F11: whether every edit touching a node's sensor
  declarations goes through one node edit transaction (the note's L7).
- Verification (assistant proposal): F01 gate, pins unchanged; F02
  viability first, gate + goal + goal-long (the track's one goal-long
  carrier: body-gene distributions move slowly), reading capacity, share
  and colour distributions beside T26.F02's baseline, kin-tag diversity and
  body events by gene; F03 viability first, gate + goal, reading both
  masks' bit frequencies. Slow tests run on all three.
