//! The body chromosome's supply (T29.F02 invariants 3 and 4): its own
//! per-unit draw after the brain's, each event's uniform gene and draws, and
//! how a body event is reported.

use proptest::prelude::*;
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};

use super::*;
use crate::config::SimulationConfig;
use crate::creature::body::default_body_ranges;
use crate::creature::founder::v3alpha1_founder_genome;
use crate::genome::body::{BodyEdit, BodyGene, BodyGenome, PhenotypeDraw};
use crate::mutation::body::{sample_body_edit, BodyOperator};
use crate::mutation::phenotype::sample_phenotype_draw;

/// `units` under `config` from `seed` on the founder.
fn birth(
    config: &MutationConfig,
    units: ChromosomeUnits,
    seed: u64,
) -> (
    CreatureGenome,
    MutationSummary,
    InheritanceMapping,
    SmallRng,
) {
    let mut genome = v3alpha1_founder_genome();
    let mut rng = SmallRng::seed_from_u64(seed);
    let (summary, inheritance) = MutationEngine::apply_mutations_on_units(
        &mut genome,
        units,
        config,
        &default_body_ranges(),
        &[0, 1],
        ParentExecuted::NONE,
        &mut rng,
        &crate::config::test_sensor_context(1),
    );
    (genome, summary, inheritance, rng)
}

/// Both chromosomes at `rate`.
fn rate(rate: f64) -> MutationConfig {
    rates(rate, rate)
}

/// The brain at `brain`, the body at `body`.
fn rates(brain: f64, body: f64) -> MutationConfig {
    MutationConfig {
        per_unit_rate: brain,
        body_per_unit_rate: body,
        ..SimulationConfig::default().mutation
    }
}

/// The body's own units: one per gene.
const BODY: u32 = BodyGenome::UNITS;

const BODY_ONLY: ChromosomeUnits = ChromosomeUnits {
    brain: 0,
    body: BODY,
};

/// The body-supply draw stream pinned: over seeds, the founder's body after
/// the body's own supply at rate 0.5 (colour switch and flip chances 0.5),
/// its event records and the next draw. Any change to a body draw, its
/// order or its arithmetic moves it.
#[test]
fn the_body_supply_draw_stream_is_pinned() {
    let mut config = rate(0.5);
    config.phenotype.channel_change_chance = 0.5;
    config.phenotype.polarity_flip_chance = 0.5;
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for seed in 0u64..512 {
        let (genome, summary, _, mut rng) = birth(&config, BODY_ONLY, seed);
        let bytes = format!(
            "{:?}{:?}{}",
            genome.body(),
            summary.events,
            rng.gen::<u64>()
        );
        for byte in bytes.bytes() {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    assert_eq!(
        hash, 14_647_668_337_749_941_437,
        "the body supply draw stream"
    );
}

/// A birth with no brain event still draws the body's supply: at rate 1.0
/// on the body's seven units, seven body events, each attempted and applied
/// with no target, no discards and `NotApplicable`, and the brain and the
/// inheritance mapping unchanged.
#[test]
fn a_zero_brain_event_birth_still_draws_and_reports_the_body_supply() {
    let (genome, summary, inheritance, _) = birth(&rate(1.0), BODY_ONLY, 11);
    let founder = v3alpha1_founder_genome();
    assert_eq!(genome.clone().with_body(*founder.body()), founder);
    assert_ne!(genome.body(), founder.body());
    assert_eq!(inheritance, InheritanceMapping::Identity);
    assert_eq!(
        (
            summary.attempted_events,
            summary.applied_events,
            summary.skipped_events
        ),
        (BODY, BODY, 0)
    );
    assert_eq!(summary.attempted_by_domain[&MutationDomain::Body], BODY);
    assert_eq!(summary.applied_by_domain[&MutationDomain::Body], BODY);
    assert_eq!(summary.not_applicable_events, BODY);
    assert_eq!(summary.birth_edge_class(), None);
    for event in &summary.events {
        assert_eq!(event.domain, MutationDomain::Body);
        assert!(matches!(event.operator, Some(MutationOperator::Body(_))));
        assert_eq!(event.target, None);
        assert!(event.discarded.is_empty());
        assert_eq!(
            event.outcome,
            MutationEventOutcome::Applied(TargetReachability::NotApplicable)
        );
    }
    let funnels: u64 = summary
        .operator_funnel_by_operator
        .values()
        .map(|funnel| funnel.applied)
        .sum();
    assert_eq!(funnels, u64::from(BODY));
}

/// The body's events follow the brain's: at rate 1.0 on three brain units
/// and the body's seven, the first three records are brain events and the
/// last seven body events.
#[test]
fn the_body_events_follow_the_brain_events() {
    let units = ChromosomeUnits {
        brain: 3,
        body: BODY,
    };
    let (_, summary, _, _) = birth(&rate(1.0), units, 5);
    assert_eq!(summary.events.len(), 10);
    assert!(summary.events[..3]
        .iter()
        .all(|event| event.domain != MutationDomain::Body));
    assert!(summary.events[3..]
        .iter()
        .all(|event| event.domain == MutationDomain::Body));
}

/// Size pressure restricts brain operators to decreasing ones but leaves
/// the body's events: a body edit changes no genome size.
#[test]
fn size_pressure_leaves_the_body_events() {
    let mut config = rate(1.0);
    config.genome_size_pressure_enabled = true;
    config.genome_size_cap = 1;
    let units = ChromosomeUnits {
        brain: 2,
        body: BODY,
    };
    let (_, summary, _, _) = birth(&config, units, 3);
    assert_eq!(summary.applied_by_domain[&MutationDomain::Body], BODY);
}

/// The production entry's units are the genome's own: its brain units and
/// the body's seven.
#[test]
fn a_genomes_own_units_are_its_brain_units_and_the_seven_body_genes() {
    let founder = v3alpha1_founder_genome();
    assert_eq!(
        ChromosomeUnits::of(&founder),
        ChromosomeUnits { brain: 80, body: 7 }
    );
}

/// Every body operator is complexity-neutral and outside the brain catalog,
/// the only operators that carry a weight and dispatch.
#[test]
fn a_body_operator_is_neutral_and_outside_the_brain_catalog() {
    for operator in BodyOperator::ALL {
        let operator = MutationOperator::Body(operator);
        assert_eq!(operator.domain(), MutationDomain::Body);
        assert!(!BrainOperator::ALL
            .map(MutationOperator::from)
            .contains(&operator));
        assert!(!operator.complexity_effect().is_decreasing());
        assert!(operator.as_key().starts_with("Body."));
    }
}

proptest! {
    /// One body event draws its gene uniformly over the seven, then that
    /// gene's draws only: the colour step's, a kin-tag bit in `0..32`, a
    /// mask bit in `0..16`, or a step
    /// uniform in `[-log_step, log_step]` of the gene's own config.
    #[test]
    fn a_body_event_draws_its_gene_then_the_genes_draws(seed in any::<u64>()) {
        let mut config = MutationConfig::default();
        config.capacity.log_step = 0.3;
        config.share.log_step = 0.7;
        let mut rng = SmallRng::seed_from_u64(seed);
        let edit = sample_body_edit(&config, &mut rng);
        let mut replay = SmallRng::seed_from_u64(seed);
        let gene = BodyGene::ALL[replay.gen_range(0..7)];
        let expected = match gene {
            BodyGene::Colour => BodyEdit::Colour(sample_phenotype_draw(&config.phenotype, &mut replay)),
            BodyGene::KinTag => BodyEdit::KinTag(replay.gen_range(0..32)),
            BodyGene::Capacity => BodyEdit::Capacity(replay.gen_range(-0.3f32..=0.3)),
            BodyGene::StealShare => BodyEdit::StealShare(replay.gen_range(-0.7f32..=0.7)),
            BodyGene::GiveShare => BodyEdit::GiveShare(replay.gen_range(-0.7f32..=0.7)),
            BodyGene::MemoryProvisioning => BodyEdit::MemoryProvisioning(replay.gen_range(0..16)),
            BodyGene::MemoryUptake => BodyEdit::MemoryUptake(replay.gen_range(0..16)),
        };
        prop_assert_eq!(edit, expected);
        prop_assert_eq!(edit.gene(), gene);
        if let BodyEdit::Colour(PhenotypeDraw { step, .. }) = edit {
            prop_assert_eq!(step, config.phenotype.channel_step.max(1));
        }
        prop_assert_eq!(rng.gen::<u64>(), replay.gen::<u64>());
    }

    /// Each chromosome draws at its own rate (T29.F04 invariant 2): the
    /// brain's events are the same whatever the body rate, which follows
    /// them; a body rate of 0 requests no body event and 1 requests one per
    /// gene, whatever the brain rate.
    #[test]
    fn each_chromosome_draws_at_its_own_rate(
        seed in any::<u64>(),
        brain_rate in 0.0f64..=1.0,
        body_rate in 0.0f64..=1.0,
        brain in 0u32..6,
    ) {
        let units = ChromosomeUnits { brain, body: BODY };
        let brain_events = |summary: &MutationSummary| -> Vec<_> {
            summary.events.iter().filter(|e| e.domain != MutationDomain::Body).cloned().collect()
        };
        let body_events = |summary: &MutationSummary| {
            summary.attempted_by_domain.get(&MutationDomain::Body).copied().unwrap_or(0)
        };
        let (_, drawn, _, _) = birth(&rates(brain_rate, body_rate), units, seed);
        let (_, off, _, _) = birth(&rates(brain_rate, 0.0), units, seed);
        let (_, full, _, _) = birth(&rates(brain_rate, 1.0), units, seed);
        prop_assert_eq!(brain_events(&drawn), brain_events(&off));
        prop_assert_eq!(brain_events(&drawn), brain_events(&full));
        prop_assert_eq!(body_events(&off), 0);
        prop_assert_eq!(body_events(&full), BODY);
        let (_, brain_off, _, _) = birth(&rates(0.0, body_rate), units, seed);
        prop_assert!(brain_events(&brain_off).is_empty());
    }

    /// The accounting invariant holds with body events, every body event
    /// applies, and the body's count never exceeds its seven units.
    #[test]
    fn body_events_keep_the_accounting_invariant(
        seed in any::<u64>(),
        per_unit_rate in 0.0f64..=1.0,
        brain in 0u32..6,
    ) {
        let units = ChromosomeUnits { brain, body: BODY };
        let (_, summary, _, _) = birth(&rate(per_unit_rate), units, seed);
        let body = summary.attempted_by_domain.get(&MutationDomain::Body).copied().unwrap_or(0);
        prop_assert!(body <= BODY);
        prop_assert_eq!(summary.applied_by_domain.get(&MutationDomain::Body).copied().unwrap_or(0), body);
        prop_assert_eq!(summary.attempted_events, summary.applied_events + summary.skipped_events);
        prop_assert_eq!(summary.events.len() as u32, summary.attempted_events);
    }
}
