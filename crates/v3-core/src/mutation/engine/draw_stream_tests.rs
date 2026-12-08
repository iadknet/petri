//! The engine's draw stream under the default `MutationConfig` (T25.F11):
//! the pin the deleted recruitment-path test held, now on the production
//! path itself.
use super::*;
use crate::creature::founder::v3alpha1_founder_genome;
use rand::{rngs::SmallRng, SeedableRng};

/// Over seeds `0..256`, the founder mutated once under `config` and the
/// sensor context of two food types: the FNV-1a hash of the mutated genome's
/// JSON, the event records (operator, target, outcome) and the RNG's next
/// draw after the birth. Any change to an operator's draws, the catalog
/// weights, the event order or the genome text moves it.
fn draw_stream_hash(config: &MutationConfig) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mut applied = 0;
    for seed in 0..256 {
        let mut genome = v3alpha1_founder_genome();
        let mut rng = SmallRng::seed_from_u64(seed);
        let summary = MutationEngine::apply_mutations_in(
            &mut genome,
            config,
            &crate::creature::body::default_body_ranges(),
            &[0, 1, 2],
            ParentExecuted::NONE,
            &mut rng,
            &crate::config::test_sensor_context(2),
        )
        .0;
        applied += summary.applied_events;
        let bytes = format!(
            "{}{:?}{}",
            serde_json::to_string(&genome).unwrap(),
            summary.events,
            rng.gen::<u64>()
        );
        for byte in bytes.bytes() {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    assert!(applied > 0, "the rate applies events on the founder");
    hash
}

/// The draw stream with both chromosomes at `0.485 / 87`, the T29.F03
/// configuration.
/// Re-pinned by T28.F01 commit 2 (kind draws `0..6`, sink draws 57 / 128,
/// field draws `0..7`) and commit 3 (bucket draws `0..34`), and by T27.F02
/// (the 136-sink catalog, the 40-opcode draw and the 72-wide
/// `NearbyCreature` family), by T27.F04 (bucket draws `0..35`, the
/// `OwnSignals` bucket), and by T31.F02 on the T27.F04 base (the 34-operator
/// Graph catalog at weight 77, the expectation-rate birth draw and the
/// modulation's `expectation_rate` JSON key).
const T29_F03_DRAW_STREAM: u64 = 2_718_550_951_258_091_495;

#[test]
fn the_default_draw_stream_is_pinned() {
    // Pinned by T25.F11 commit 3 after two agreeing runs; re-pinned by
    // T25.F12 commit 2 (the learning catalog, the target draw over edges and
    // slots, the bundle birth draws and the genome JSON key `learning`);
    // re-pinned by T29.F02 (the 0.485 / 85 rate, the body supply after the
    // brain events and the body in the genome JSON); re-pinned by T29.F03 (the
    // 0.485 / 87 rate, the two memory-mask genes and their draws, the masks in
    // the genome JSON); re-pinned by T29.F04 (the body default 0.1, the
    // sweep's pick; at the brain's rate the stream is `T29_F03_DRAW_STREAM`).
    // Re-pinned by T28.F01 commit 2 (kind draws `0..6`, sink draws 57 / 128,
    // field draws `0..7`); re-pinned by T28.F01 commit 3 (bucket draws
    // `0..34`); re-pinned by T27.F02 (the 136-sink catalog, the 40-opcode
    // draw and the 72-wide `NearbyCreature` family); re-pinned by T27.F04
    // (bucket draws `0..35`, the `OwnSignals` bucket); re-pinned by T31.F02
    // on the T27.F04 base (the 34-operator Graph catalog at weight 77, the
    // expectation-rate birth draw and the modulation's `expectation_rate`
    // JSON key).
    assert_eq!(
        draw_stream_hash(&MutationConfig::default()),
        6_822_841_483_514_033_480,
        "the default draw stream"
    );
}

/// Equal rates are T29.F03 (T29.F04 invariant 3): with the body drawing at
/// the brain's rate, every draw is the single-rate stream's.
#[test]
fn equal_chromosome_rates_draw_the_t29_f03_stream() {
    let config = MutationConfig {
        per_unit_rate: 0.485 / 87.0,
        body_per_unit_rate: 0.485 / 87.0,
        ..MutationConfig::default()
    };
    assert_eq!(draw_stream_hash(&config), T29_F03_DRAW_STREAM);
}
