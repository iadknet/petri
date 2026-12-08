use rand::Rng;

use crate::config::MutationConfig;
use crate::contracts::{NodeId, SensorContext};
use crate::genome::body::{BodyGenome, BodyRanges};
use crate::genome::learning::InheritanceMapping;
use crate::genome::validity::GenomeValidityError;
use crate::genome::CreatureGenome;
use crate::mutation::body::sample_body_edit;
use crate::mutation::graph::GraphMutator;
use crate::mutation::input_ref::InputRefMutator;
use crate::mutation::pressure;
use crate::mutation::reachability::{BirthMembership, ParentExecuted, TargetSelector, TargetSets};
use crate::mutation::topology::TopologyMutator;
use crate::mutation::types::{
    BrainDomain, BrainOperator, EventReport, MutationDomain, MutationEventOutcome,
    MutationEventRecord, MutationOperator, MutationSkipReason, MutationSummary, TargetReachability,
};
use crate::mutation::vm::VmMutator;

/// The genome units each chromosome exposes to the per-unit supply
/// (T29.F02 invariant 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChromosomeUnits {
    /// The brain's units: its trials before the brain events.
    pub brain: u32,
    /// The body's units: its trials after the brain events.
    pub body: u32,
}

impl ChromosomeUnits {
    /// A genome's own exposure: its [`CreatureGenome::brain_units`] and
    /// [`BodyGenome::UNITS`].
    #[must_use]
    pub fn of(genome: &CreatureGenome) -> Self {
        Self {
            brain: genome.brain_units(),
            body: BodyGenome::UNITS,
        }
    }
}

/// Draw requested supply from normalized config, independently of operator success.
///
/// The one supply rule (T11.F19, T11.F20, T29.F04): one Bernoulli trial per
/// unit at its chromosome's `rate`, so the count is `Binomial(units, rate)`
/// with no trigger, minimum, maximum, or continuation. The caller supplies
/// `units` and the rate.
fn requested_event_count(rate: f64, units: u32, rng: &mut impl Rng) -> u32 {
    (0..units).map(|_| u32::from(rng.gen_bool(rate))).sum()
}

/// What one attempted mutation event produced, once an operator of the drawn
/// domain accepted the attempt.
struct SelectedEvent {
    operator: MutationOperator,
    /// The reachability and what the event reported (vote-sink class, bundle
    /// edits, broadcast, the node it added or removed), counted only when it
    /// commits (T25.F03).
    result: Result<(TargetReachability, EventReport), MutationSkipReason>,
    executed_hits: u32,
    /// The index this event's kept selector first returned, into the genome as
    /// it stood before the event (T13.F01).
    first_pick: Option<usize>,
}

/// What every event of one birth selects and applies under: the run's
/// configuration and sensor context and the birth's size-pressure state.
struct BirthDraw<'a> {
    config: &'a MutationConfig,
    context: &'a SensorContext,
    restricted: bool,
    executed_bias: f64,
}

impl BirthDraw<'_> {
    /// Select an operator of `domain` by weight and apply it through the
    /// gate, discarding each operator that reports no applicable site (with
    /// the node its selector first picked, T13.F01) and drawing again among
    /// the rest. `None` when every operator of the domain was discarded.
    fn select_and_apply(
        &self,
        domain: BrainDomain,
        genome: &mut CreatureGenome,
        sets: &TargetSets<'_>,
        node_ids: &[NodeId],
        discarded: &mut Vec<(MutationOperator, Option<NodeId>)>,
        rng: &mut impl Rng,
    ) -> Option<SelectedEvent> {
        let config = self.config;
        let mut available: Vec<(BrainOperator, u16)> = domain
            .catalog()
            .iter()
            .copied()
            .filter(|op| !self.restricted || op.complexity_effect().is_decreasing())
            .map(|op| (op, op.weight(config)))
            .filter(|&(_, weight)| weight > 0)
            .collect();
        let bias = pressure_adjusted_bias(
            domain.reachable_bias(&config.reachable_bias),
            self.restricted,
        );
        while !available.is_empty() {
            let idx = select_weighted_index(&available, |(_, weight)| weight, rng);
            let (brain_operator, _) = available[idx];
            let operator = MutationOperator::from(brain_operator);
            let mut targets = sets.selector(bias, self.executed_bias);
            let result = apply_event(
                genome,
                brain_operator,
                &mut targets,
                rng,
                config,
                self.context,
            );
            if matches!(result, Err(MutationSkipReason::NoApplicableTarget)) {
                discarded.push((
                    operator,
                    targets.first_pick().and_then(|i| node_ids.get(i).copied()),
                ));
                available.swap_remove(idx);
                continue;
            }
            return Some(SelectedEvent {
                operator,
                result,
                executed_hits: targets.executed_hits(),
                first_pick: targets.first_pick(),
            });
        }
        None
    }
}

/// Orchestrates genome mutation events for offspring.
pub struct MutationEngine;

impl MutationEngine {
    /// Apply mutation events to a child genome using the configured number of
    /// available food types for typed input-ref/topology sampling.
    ///
    /// The engine half of a birth: a production birth, and every reading
    /// that promises one, reaches it through the birth constructor's
    /// mutation step (`creature::birth::MutationStep`), which adds the body
    /// clamp. The supply draws run on the genome's own [`ChromosomeUnits`],
    /// read once before any event. The child starts as the parent's copy, so
    /// these are the parent's. Body edits apply under `ranges` (`creature::body`).
    /// Returns the summary beside the birth's inheritance mapping: every
    /// committed event's mapping composed in order (T29.F01 invariant 5);
    /// callers that only screen genomes ignore it.
    pub fn apply_mutations_in(
        genome: &mut CreatureGenome,
        config: &MutationConfig,
        ranges: &BodyRanges,
        parent_reachable_nodes: &[usize],
        parent_executed: ParentExecuted<'_>,
        rng: &mut impl Rng,
        context: &SensorContext,
    ) -> (MutationSummary, InheritanceMapping) {
        let units = ChromosomeUnits::of(genome);
        Self::apply_mutations_on_units(
            genome,
            units,
            config,
            ranges,
            parent_reachable_nodes,
            parent_executed,
            rng,
            context,
        )
    }

    /// [`Self::apply_mutations_in`] with the supply draws on caller-supplied
    /// per-chromosome counts (T29.F02 invariant 3, T29.F04): `Binomial(units.brain,
    /// per_unit_rate)` brain events run first (the size-pressure draw, the
    /// two-layer dispatch, the gate, the mappings), then
    /// `Binomial(units.body, body_per_unit_rate)` body events, each drawing its
    /// gene uniformly and that gene's draws (`mutation::body`), applied under
    /// `ranges`. A body event is never rejected, ignores the size-pressure
    /// restriction and maps every learnable to itself. The drift walk passes
    /// the founder's counts (T11.F20), the one-event screen `(1, 0)`; engine
    /// tests pass explicit counts (rate 1.0 on N units requests exactly N).
    ///
    /// `parent_reachable_nodes` and `parent_executed` are sorted parent node
    /// indices. Every target draw sees them through [`BirthMembership`]: a
    /// child node counts as a member only when the parent carried it, however
    /// earlier events of this birth removed or added nodes (T11.F24).
    #[allow(clippy::too_many_arguments)]
    pub fn apply_mutations_on_units(
        genome: &mut CreatureGenome,
        units: ChromosomeUnits,
        config: &MutationConfig,
        ranges: &BodyRanges,
        parent_reachable_nodes: &[usize],
        parent_executed: ParentExecuted<'_>,
        rng: &mut impl Rng,
        context: &SensorContext,
    ) -> (MutationSummary, InheritanceMapping) {
        let brain_events = requested_event_count(config.per_unit_rate, units.brain, rng);
        let (mut summary, inheritance) = if brain_events == 0 {
            (MutationSummary::zero(), InheritanceMapping::Identity)
        } else {
            Self::apply_brain_events(
                genome,
                brain_events,
                config,
                parent_reachable_nodes,
                parent_executed,
                rng,
                context,
            )
        };
        for _ in 0..requested_event_count(config.body_per_unit_rate, units.body, rng) {
            let edit = sample_body_edit(config, rng);
            genome.body_mut().apply(edit, ranges);
            summary.record_body_event(edit.gene().into());
        }
        (summary, inheritance)
    }

    /// The brain loop of one birth: `event_count` brain events, each through
    /// the two-layer dispatch and the gate.
    fn apply_brain_events(
        genome: &mut CreatureGenome,
        event_count: u32,
        config: &MutationConfig,
        parent_reachable_nodes: &[usize],
        parent_executed: ParentExecuted<'_>,
        rng: &mut impl Rng,
        context: &SensorContext,
    ) -> (MutationSummary, InheritanceMapping) {
        // Genome size pressure: compute once before the event loop.
        let restricted = config.genome_size_pressure_enabled
            && pressure::is_restricted(genome.genome_size(), config.genome_size_cap, rng);

        // The parent's recently executed nodes, derived once for a birth that
        // draws events. Under size-pressure restriction the executed layer is
        // off, so the inverted reachable bias prunes unreachable structure
        // first and the executed core is never targeted for removal.
        let executed = parent_executed.resolve(config.executed_window_ticks);
        let draw = BirthDraw {
            config,
            context,
            restricted,
            executed_bias: if restricted {
                0.0
            } else {
                config.executed_bias
            },
        };
        // The parent's sets are the targeting policy (T11.F17); which current
        // child nodes are their members follows the birth's removals and
        // additions (T11.F24).
        let mut membership = BirthMembership::new(
            parent_reachable_nodes,
            executed.as_ref(),
            genome.nodes().len(),
        );

        let mut summary = MutationSummary::zero();
        // The birth's mapping: a committed event's composes in; a rejected
        // event's vanished with its genome edits in the gate.
        let mut inheritance = InheritanceMapping::Identity;
        // Reused across events: the ids the genome carries before each event,
        // so a selected index can be recorded as the node it named (T13.F01)
        // and membership can follow the event.
        let mut node_ids: Vec<NodeId> = Vec::with_capacity(genome.nodes().len());
        for _ in 0..event_count {
            node_ids.clear();
            node_ids.extend(genome.nodes().iter().map(|node| node.node_id));
            // Every operator this event tried and threw away for reporting no
            // applicable site, with the node it first selected (T13.F01).
            let mut discarded: Vec<(MutationOperator, Option<NodeId>)> = Vec::new();
            // Two-layer dispatch: mesh (Topology) vs node-internal (VM, Graph,
            // InputRef at equal probability).
            let brain_domain = if rng.gen_bool(config.mesh_layer_probability) {
                BrainDomain::Topology
            } else {
                match rng.gen_range(0u8..3) {
                    0 => BrainDomain::Vm,
                    1 => BrainDomain::Graph,
                    _ => BrainDomain::InputRef,
                }
            };
            let domain = MutationDomain::from(brain_domain);
            let selected = draw.select_and_apply(
                brain_domain,
                genome,
                &membership.sets(),
                &node_ids,
                &mut discarded,
                rng,
            );
            let Some(SelectedEvent {
                operator,
                result,
                executed_hits,
                first_pick,
            }) = selected
            else {
                // Every operator of the drawn domain reported no applicable
                // site, so the attempt belongs to the domain, not an operator.
                summary.record_domain_skip(domain, MutationSkipReason::NoApplicableTarget);
                summary.record_event(MutationEventRecord {
                    domain,
                    operator: None,
                    // The first node any discarded operator selected, which is
                    // what separates "selected, no applicable site" from
                    // "no eligible node".
                    target: discarded.iter().find_map(|&(_, pick)| pick),
                    outcome: MutationEventOutcome::Skipped(MutationSkipReason::NoApplicableTarget),
                    discarded,
                });
                continue;
            };
            summary.record_attempt(domain, operator);
            summary.record_event(MutationEventRecord {
                domain,
                operator: Some(operator),
                target: first_pick.and_then(|index| node_ids.get(index).copied()),
                outcome: match result {
                    Ok((reachability, _)) => MutationEventOutcome::Applied(reachability),
                    Err(reason) => MutationEventOutcome::Skipped(reason),
                },
                discarded,
            });

            match result {
                Ok((reachability, report)) => {
                    summary.record_applied(domain, operator);
                    summary.record_bundle_edits(operator, report.bundle_edits);
                    if let Some(broadcast) = report.broadcast {
                        summary.record_broadcast(broadcast);
                    }
                    if let Some(class) = report.class {
                        summary.record_vote_edge_class(class);
                    }
                    if let Some(added) = report.added_node {
                        summary.record_added_node(operator, genome.nodes()[added].input_refs());
                    }
                    summary.record_reachability(reachability);
                    summary.record_executed_targets(executed_hits);
                    debug_assert_eq!(
                        report.removed_node.is_some(),
                        genome.nodes().len() + 1 == node_ids.len(),
                        "{operator:?}: the node count falls by one exactly when a removal is reported"
                    );
                    membership.observe_event(report.removed_node);
                    inheritance = report.inheritance.after(&inheritance);
                }
                // A skipped attempt restored the genome, so membership stands.
                Err(reason) => summary.record_skipped(operator, reason),
            }
        }

        (summary, inheritance)
    }
}

/// Under active genome-size pressure restriction, invert reachability targeting so
/// decreasing operators preferentially prune unreachable structure first.
fn pressure_adjusted_bias(base_bias: f64, restricted: bool) -> f64 {
    if restricted {
        -base_bias
    } else {
        base_bias
    }
}

pub(in crate::mutation) fn select_weighted_index<T: Copy>(
    options: &[T],
    mut weight_of: impl FnMut(T) -> u16,
    rng: &mut impl Rng,
) -> usize {
    debug_assert!(!options.is_empty(), "weighted selection requires options");
    let total_weight: u16 = options.iter().copied().map(&mut weight_of).sum();
    debug_assert!(
        total_weight > 0,
        "weighted selection requires positive total weight"
    );
    let mut draw = rng.gen_range(0..total_weight);
    for (idx, op) in options.iter().copied().enumerate() {
        let weight = weight_of(op);
        if draw < weight {
            return idx;
        }
        draw -= weight;
    }
    unreachable!("weight draw must return an index");
}

/// Apply one mutation event with the genome validity gate: snapshot the
/// genome, apply, and commit when the event applied and
/// [`CreatureGenome::validate`] passes (T25.F03, T30.F05); otherwise restore
/// the snapshot. A rejected event leaves the
/// draft exactly as it was, and its report, the inheritance mapping
/// included, is dropped with the `Err`. Shared by all four domains.
fn apply_gated<T>(
    genome: &mut CreatureGenome,
    apply: impl FnOnce(&mut CreatureGenome) -> Result<T, MutationSkipReason>,
) -> Result<T, MutationSkipReason> {
    let snapshot = genome.clone();
    let result = apply(genome).and_then(|applied| match genome.validate() {
        Ok(()) => Ok(applied),
        Err(GenomeValidityError::Graph { .. }) => Err(MutationSkipReason::GraphInvariantViolation),
        Err(GenomeValidityError::EmptyNodeList | GenomeValidityError::DuplicateNodeId { .. }) => {
            Err(MutationSkipReason::ParseabilityViolation)
        }
    });
    if result.is_err() {
        *genome = snapshot;
    }
    result
}

/// Apply `operator` through its domain's production entry, ungated: the one
/// dispatch from the brain catalog to the four domain mutators. The engine
/// gates it ([`apply_event`]); the per-operator battery and the
/// recruitment-path replay call it directly. Body events never come here:
/// `MutationEngine::apply_mutations_on_units` draws and applies them by gene.
pub(crate) fn dispatch(
    genome: &mut CreatureGenome,
    operator: BrainOperator,
    targets: &mut TargetSelector<'_>,
    rng: &mut impl Rng,
    config: &MutationConfig,
    context: &SensorContext,
) -> Result<(TargetReachability, EventReport), MutationSkipReason> {
    match operator {
        BrainOperator::Topology(op) => {
            TopologyMutator::apply_in(genome, op, targets, rng, config, context)
        }
        BrainOperator::Vm(op) => VmMutator::apply(genome, op, targets, rng, config),
        BrainOperator::Graph(op) => {
            GraphMutator::apply_classified(genome, op, targets, rng, config, context)
        }
        BrainOperator::InputRef(op) => {
            InputRefMutator::apply_classified(genome, op, targets, rng, config, context)
        }
    }
}

/// Apply one mutation event through the gate: what it reports counts only
/// when it commits, so a rolled-back event reports no bundle edits, broadcast
/// or class (T25.F03, T25.F08).
pub(crate) fn apply_event(
    genome: &mut CreatureGenome,
    operator: BrainOperator,
    targets: &mut TargetSelector<'_>,
    rng: &mut impl Rng,
    config: &MutationConfig,
    context: &SensorContext,
) -> Result<(TargetReachability, EventReport), MutationSkipReason> {
    apply_gated(genome, |genome| {
        dispatch(genome, operator, targets, rng, config, context)
    })
}

#[cfg(test)]
pub(crate) mod test_support;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod membership_tests;

#[cfg(test)]
mod bundle_tests;

#[cfg(test)]
mod draw_stream_tests;

#[cfg(test)]
mod body_supply_tests;
