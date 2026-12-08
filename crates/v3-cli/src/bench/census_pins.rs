//! Census pins (T30.F13): every population census the benchmark report and
//! the NDJSON stream emit, pinned on fixture populations against the code
//! before the censuses moved into core's readers. A pin that moves is a
//! defect; only the call expressions below may change, never the literals,
//! except under a predeclared re-pin. T30.F15 re-pinned one literal,
//! `NDJSON_PINS` `stream`: its `tick_sample` and `run_completed` mean
//! energies are now core's `f64` mean cast to `f32`. T25.F12 commit 2 (the
//! one learning type, its catalog and birth draws, `bundles-v2`, the
//! census's source keys and carriers) re-pinned every moved table. T29.F02
//! (body genes: the 85-unit founder, the body's own supply and the sample
//! `body` block) re-pinned every moved table and added the `body` pins.
//! T29.F03 (the 87-unit founder, the two memory-mask genes and their draws,
//! the `body` block's mask bit frequencies) re-pinned every moved table.
//! T31.F01 (the census's reward-source rows) re-pinned the eight literals
//! holding a `plasticity_census` block: `REPORT_PINS`
//! `persistence[i].last.plasticity_census` and `persistence[i].samples` for
//! `i` in 0..3, `CRAFTED_PINS` `sample` and `EXTINCT_PINS` `sample`; each
//! one's JSON without `edges_by_reward_source` and `scales_by_reward_source`
//! is its value before F01. T29.F04 task 1 (the config's
//! `mutation.body_per_unit_rate` at `per_unit_rate`'s value, the `body`
//! block's `rgb_spread` and `rgb_distance_from_founder`, the drift
//! `supply_rule` text naming both rates) re-pinned the fifteen moved
//! literals: `REPORT_PINS` `cases[i].case`, `cases[i].drift_depth`,
//! `persistence[i].last.body` and `persistence[i].samples` for `i` in 0..3
//! and `deterministic.profile`, `CRAFTED_PINS` `sample` and `NDJSON_PINS`
//! `stream`; with those three keys removed, the old supply-rule text and the
//! config digest taken without the new key, every one is its value before.
//! T29.F04 task 3 (`mutation.body_per_unit_rate` 0.1, the sweep's pick, so
//! every birth draws its body events at the body's own rate) re-pinned the
//! 161 moved literals: 157 `REPORT_PINS`, `CRAFTED_PINS`
//! `evolved_neighborhood`, `neighborhood_read` and `read_exposure`, and
//! `NDJSON_PINS` `stream`; restoring the body default to `per_unit_rate`'s
//! value restores every one.
//! T28.F01 commit 2 (kind draws `0..6`, sink draws 57 / 128, field draws
//! `0..7`, two action types and two death causes in every per-type block)
//! re-pinned the 129 moved literals across `REPORT_PINS`, `CRAFTED_PINS` and
//! `NDJSON_PINS` after two agreeing runs, and added the three
//! `REPORT_PINS` `cases[i].carrying` pins. T28.F01 commit 3 (bucket draws `0..34`, the four
//! carry slot families in `input_use`, `input-use-v6`) re-pinned the 124
//! moved literals after two agreeing runs.
//! T28.F02 commit 2 (the `food_buried` row in each `carrying` block's
//! `material_flows`) re-pinned the three `REPORT_PINS`
//! `cases[i].carrying` literals; every other pin holds. T28.F02 commit 3
//! (the sample's `barrier_cells` and `construction_counts`, the case
//! `construction` block) re-pinned the five literals holding a sample,
//! `REPORT_PINS` `persistence[i].samples`, `CRAFTED_PINS` `sample` and
//! `EXTINCT_PINS` `sample`, and added the nine `cases[i].construction`,
//! `persistence[i].last.barrier_cells` and
//! `persistence[i].last.construction_counts` pins. T28.F02 commit 4 (the
//! Orchards recipe's boulder scatter, which the pin fixture's first world
//! runs) re-pinned the 72 moved `REPORT_PINS` literals: `cases[0]`,
//! `persistence[0]`, and the `deterministic` and `goal_indicators` blocks
//! that aggregate them; restoring the recipe restores every one.
//! T27.F02 (the 136-sink catalog, the 40-opcode draw, the 72-wide
//! `NearbyCreature` family, the `sensor_census` `read` field, `bundles-v3`
//! sources and the new `signals` block, `input-use-v7`) re-pinned the 71
//! moved literals after two agreeing runs and added the three `REPORT_PINS`
//! `cases[i].signals` pins. On the rebase onto T28.F02 (`e7b50f368`) the
//! combined tree re-pinned the 33 moved literals (31 `REPORT_PINS`, `CRAFTED_PINS`
//! `sample` and `selected_cohort`, `EXTINCT_PINS` `sample`) from the tests'
//! own output after two agreeing runs and kept the `persistence[0].last.signals`
//! pin; `NDJSON_PINS` and `BUNDLE_PINS` hold.
//! T30.F25 (the drive census reads each edge's genomic weight, bundle
//! members included, `drives-v3`) re-pinned the three `REPORT_PINS`
//! `cases[i].drives` literals after two agreeing runs; only the version
//! moved: with `version` set back to `drives-v2` every block holds its
//! previous pin, so no block's counts moved.
//! T27.F04 commit 2 (bucket draws `0..35`, the `OwnSignals` family in
//! `input_use`, `input-use-v8`) re-pinned the ten moved literals after two
//! agreeing runs: `REPORT_PINS` `cases[i].input_use`,
//! `cases[i].mutation_effects` and `cases[i].mutational_neighborhood` for
//! `i` in 0..3, and `CRAFTED_PINS` `evolved_neighborhood`; every other pin
//! holds.
//! T31.F02 on the T27.F04 base (the 34-operator Graph catalog at weight 77,
//! the expectation-rate birth draw, the modulation's `expectation_rate` JSON
//! key and the reward law against the expectation on the energy-scaled bank)
//! re-pinned the 112 moved literals across `REPORT_PINS`, `CRAFTED_PINS` and
//! `NDJSON_PINS` from the tests' own output after two agreeing runs, among
//! them T27.F04's ten; `EXTINCT_PINS` and `BUNDLE_PINS` hold.
//!
//! Each pin hashes a sorted-key JSON rendering (`serde_json::Value`), so a
//! mismatch names the block and prints its JSON for a diff against the
//! pre-move commit.

use std::collections::BTreeMap;

use serde_json::Value;
use sha2::{Digest, Sha256};

use super::profiles::{goal_profile_params, NeighborhoodSizes, ProfileParams};
use super::run::build_report;

fn digest(value: &Value) -> String {
    let text = serde_json::to_string(value).expect("a JSON value serializes");
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

/// Compare each named block's digest to its pin, printing every moved
/// block's JSON before failing.
fn assert_pins(blocks: &BTreeMap<String, Value>, pins: &[(&str, &str)]) {
    let measured: BTreeMap<&str, String> = blocks
        .iter()
        .map(|(key, value)| (key.as_str(), digest(value)))
        .collect();
    let expected: BTreeMap<&str, String> = pins
        .iter()
        .map(|&(key, hash)| (key, hash.to_string()))
        .collect();
    let mut moved = Vec::new();
    for (key, hash) in &measured {
        if expected.get(key) != Some(hash) {
            eprintln!("moved pin {key}: {hash}\n{}", blocks[*key]);
            moved.push(*key);
        }
    }
    assert_eq!(
        measured.keys().collect::<Vec<_>>(),
        expected.keys().collect::<Vec<_>>(),
        "the pinned block set"
    );
    assert!(moved.is_empty(), "moved pins: {moved:?}");
}

/// The goal world set shrunk to a population that lives long enough to
/// carry several clades, generations, pending births, mutated structure and
/// plastic edges, with every goal-only indicator measured at small sizes.
fn pin_params() -> ProfileParams {
    let mut params = goal_profile_params();
    params.width = 40;
    params.height = 40;
    params.founders = 48;
    params.ticks = 45;
    params.neighborhood = NeighborhoodSizes {
        founder_operator_trials: 1,
        founder_births: 2,
        evolved_operator_trials: 1,
        evolved_births: 2,
        read_sample: 3,
        read_births: 2,
    };
    params.drift = Default::default();
    params.mutation_effects = Default::default();
    params
}

/// Every key of the report's `deterministic` block, the goal indicators and
/// each case's tracking, and the first case's population samples one by one.
fn report_blocks() -> BTreeMap<String, Value> {
    let report = build_report(&pin_params(), "t30-f13-census-pins").expect("a valid profile");
    let deterministic =
        serde_json::to_value(&report.deterministic).expect("the deterministic block serializes");
    let mut blocks = BTreeMap::new();
    for (key, value) in deterministic.as_object().expect("an object") {
        if key != "goal_indicators" {
            blocks.insert(format!("deterministic.{key}"), value.clone());
        }
    }
    let indicators = &deterministic["goal_indicators"];
    for (key, value) in indicators.as_object().expect("an object") {
        if key != "cases" && key != "population_persistence" {
            blocks.insert(format!("goal_indicators.{key}"), value.clone());
        }
    }
    for (index, case) in indicators["cases"]
        .as_array()
        .expect("case rows")
        .iter()
        .enumerate()
    {
        for (key, value) in case.as_object().expect("an object") {
            blocks.insert(format!("cases[{index}].{key}"), value.clone());
        }
    }
    for (index, row) in indicators["population_persistence"]["per_seed"]
        .as_array()
        .expect("persistence rows")
        .iter()
        .enumerate()
    {
        let samples = row["samples"].as_array().expect("samples");
        let mut head = row.clone();
        head.as_object_mut().expect("an object").remove("samples");
        blocks.insert(format!("persistence[{index}]"), head);
        let last = samples.last().expect("a final sample");
        for (key, value) in last.as_object().expect("an object") {
            blocks.insert(format!("persistence[{index}].last.{key}"), value.clone());
        }
        blocks.insert(
            format!("persistence[{index}].samples"),
            Value::Array(samples.clone()),
        );
    }
    blocks
}

#[test]
fn every_report_census_keeps_its_pre_move_value() {
    let blocks = report_blocks();
    print_pins("REPORT", &blocks);
    assert_pins(&blocks, REPORT_PINS);
}

#[rustfmt::skip]
const REPORT_PINS: &[(&str, &str)] = &[
    ("cases[0].action_attempts", "5212d4d63e15a5e15204596a60e48bc5f6e752ae36f1f47d116ca9f304e3846e"),
    ("cases[0].avoidable_blocked_share_of_all_moves_by_reader_state", "d6e956e7083596800ff1d6b6c7d437abab9918725ee1f04f8a9d8323e4660d95"),
    ("cases[0].barrier_blocked_fraction_by_reader_state", "7f2eec926fafe0adf6fd35695f45769021a16017a40ebc3e5a7a0155dbcfad56"),
    ("cases[0].blocked_move_fraction", "fa818456fb203cd36a774431beabeb1ae396c117bff4aaef0728a68724b52003"),
    ("cases[0].carrying", "f446e8ce3cc8dc18283a1d6f418d8e94463d0df58f277990948862d651706c37"),
    ("cases[0].construction", "cee9c04da0a2f421419087b2e81599b1c94b4b0f8592de6484274d4c62b877df"),
    ("cases[0].case", "60d74685890634abc0ebd084cd0e9e3424170d14797027d81744ba1ba3398ab1"),
    ("cases[0].cognition", "81dd181792f1209310f9223771ba20e2afb7893330e9d8e57d781ad317f0627a"),
    ("cases[0].drift_depth", "d35912a3d48e067be4b556ffe167e8f90a2405e739cd1903b1b0fc06af7ff698"),
    ("cases[0].drives", "3c4538f497befda7ed9272441e45c2704c6d72283454288abc425d0436dd9b70"),
    ("cases[0].energy_flows", "9e84d010b64da84ebcc42a0508d549b83e70ae3413a07b1def7e7dd5f520b3e7"),
    ("cases[0].food_density_total", "1df5c879b0866c22727ca378d24adf80fb2c6016d4228900076178233754aabb"),
    ("cases[0].gestation", "503c37436f708779aa46f7e3505255be7f62c2fa8a78024e9200ea8b5864d85d"),
    ("cases[0].giving", "dc9dfbd44a34a86675c8c6ebb80b4ddd82783838104680df96142b26cce80cea"),
    ("cases[0].grazed_cell_share", "5e76fc6aae5b777f9e24a0b46d3c1b19b756cc30cff78aa43e5f91c92469e2be"),
    ("cases[0].grazing_modifier_mean", "ee2198a948cf3809da8a5dfd0484fa818dc079fbd92c6b6ab4884b0368dcff15"),
    ("cases[0].input_use", "79aeadfacda882fa6e082ac48e74524889d910e43faee0a72d2e9aa36dac9fa4"),
    ("cases[0].mesh_dispatches_energy_exhausted_total", "5feceb66ffc86f38d952786c6d696c79c2dbc239dd4e91b46729d73a27fb57e9"),
    ("cases[0].mortality", "1af97c99e89dad4f68b2414254426bd9e6cc2d0c0766de130b947644f6e28f3f"),
    ("cases[0].move_attempts_with_barrier_neighbor_by_reader_state", "4d1106ae1bb1ddf2801050c5c431d2398dbc73e1f5c6ab1a58d9446a57b3910a"),
    ("cases[0].moves_attempted_total", "9e645831962e43f534afd60532328ba5ab4eefea6e73765fb9690e4d395112f8"),
    ("cases[0].moves_blocked_avoidable_by_reader_state", "2ff1a178b1066d02a94de5b0b47fd1687c71139545bd05b85da255a717aff3bc"),
    ("cases[0].moves_blocked_barrier_total", "3fdba35f04dc8c462986c992bcf875546257113072a909c162f7e470e581e278"),
    ("cases[0].moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "c27b7f37e9fc1c512d9e576182a81e02e78a9383ce3bee0ec4234b1d12c50f66"),
    ("cases[0].moves_blocked_total_by_cause", "6337a552df2e49c01441a7307ea48e1517ae5143f4f8dc48dbdbf73114e3047d"),
    ("cases[0].mutation_effects", "baf58f395b27ca62600b08ab5e592e764086556733f1933b6cf6644c681763b3"),
    ("cases[0].mutation_outcome_summary", "b38742bcaec0a8011d1900f009f3e26a8797c07a7dead01cf375253f22fc20e1"),
    ("cases[0].mutation_supply", "a5a0813007f4fef295a4577ce15529879c5c5cdf5e8205df02834c6355052f59"),
    ("cases[0].mutation_value_totals_by_birth_edge_class", "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"),
    ("cases[0].mutation_value_totals_by_operator", "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"),
    ("cases[0].mutational_neighborhood", "6b0c666289d48a5634dec95e976e03f93951514f05ce3415fa9ede0997a90c03"),
    ("cases[0].neighborhood_read", "165ff288499d21551229e9c679197579f18740aadbedb9b684ab1b510b892109"),
    ("cases[0].predation", "9ecdde608453a8db80d2a45463c02cf31564f7300761ad47972d8b9aa8f56236"),
    ("cases[0].reachable_structure_size_distribution", "b4b420cf223870c33f61a99e4666e8ecdeeccb9d25773ca5480e87bb0481e8aa"),
    ("cases[0].reproductive_success_by_cognitive_class", "72d36bd8625b42ef6d070e52cd36d094d39a568139ec2400890fa9facb7ea5c0"),
    ("cases[0].ring_rules", "511f883e7a3f62ab636cad8ff1af2ead0574f487d16635dc10ed7fc531c6bd29"),
    ("cases[0].surviving_clade_profiles", "1984894a962d20a94cca941bd6e2ce08e982153444cdae1d52accd47175e60d3"),
    ("cases[0].typed_eat_share", "02a93bda4e2e68b510052110c367661984400806d4bae4426470d0c0ca11ab52"),
    ("cases[0].typed_eats_failed_total", "3d5812abc84c11768aa73a732c85d75dbed439188f5bb3239e9b762ea31d9862"),
    ("cases[0].typed_eats_total", "31cf40d110f5a53c4b636315169a5af3d4a45c59be2f052baaee5af3169c7cd9"),
    ("cases[1].action_attempts", "b43963c2f7f849f6f63740426e1e82956371cda33dd2e206863e3f17ab3846e6"),
    ("cases[1].avoidable_blocked_share_of_all_moves_by_reader_state", "63e4eb12a226dba9d24481854bc725153f56d7290a95cf5e72c29078a1b6037b"),
    ("cases[1].barrier_blocked_fraction_by_reader_state", "50595fef4b450e411f57bbcfde0faac1a7c2c27de32b5d3df83eb4e16893fe30"),
    ("cases[1].blocked_move_fraction", "11d891d200bd3e03d289517098fa55cb705aead47d9278ac210cba26ac682abf"),
    ("cases[1].carrying", "8fa3b19303103cb324a8bfc7ff3a095d9aae4c8d84e0dabc9ed10f987a477081"),
    ("cases[1].construction", "381bb34b6a9ed7a9a0553faeb5b04bd22b48a50a6f3ce8faa4afdca2c69f4f6f"),
    ("cases[1].case", "cd7e25c5b928741b02eb4f7f9ea6116cfb1a1d4edf259fd103349390cc6c5f36"),
    ("cases[1].cognition", "81dd181792f1209310f9223771ba20e2afb7893330e9d8e57d781ad317f0627a"),
    ("cases[1].drift_depth", "feef28e33963dc58ac31cb082be3551129f730d0f96943b1b22b61691dfa6591"),
    ("cases[1].drives", "88945814a73036a348766afe250fe34b3a57e3a9f2a76c831cc5c1bd2ac5c3c2"),
    ("cases[1].energy_flows", "fb91fee756f4bde30e4b926e59ff75208367bdd9cd6a497b84eaa29ec13feaa6"),
    ("cases[1].food_density_total", "8bf8b351bdc4f61509dd40016fee6ad29c11da7c0f0be1b45bc7300cdcae4ae9"),
    ("cases[1].gestation", "513197df868dd1064e31862bd8ac4809f024f67ff27d3a04e9ffcc4522151439"),
    ("cases[1].giving", "dc9dfbd44a34a86675c8c6ebb80b4ddd82783838104680df96142b26cce80cea"),
    ("cases[1].grazed_cell_share", "acb703f8a64306d4bf355233fd00707f3714b20248ec21b3c272d9a7f3e9a233"),
    ("cases[1].grazing_modifier_mean", "ae6c2f851a2a1c77ab0446ee848fd13811373add2738bfaca0b2ac6c52240577"),
    ("cases[1].input_use", "2e5b329f9fad8713ac34d83ce5990802504503ed2cf17692b444d28a0eb63811"),
    ("cases[1].mesh_dispatches_energy_exhausted_total", "5feceb66ffc86f38d952786c6d696c79c2dbc239dd4e91b46729d73a27fb57e9"),
    ("cases[1].mortality", "16e36e613709966d9caf23b08de4eb0a004ee5404c9ed3a67e332b0ad613ebbe"),
    ("cases[1].move_attempts_with_barrier_neighbor_by_reader_state", "d64bec16e6e7070df48b56cdb7afd0390bc4d7680a46d9209c25577055078816"),
    ("cases[1].moves_attempted_total", "bc83cbb2d6dcba934deedb695609dd3ae689a72b210a8f1b86f6b1bc4c68d348"),
    ("cases[1].moves_blocked_avoidable_by_reader_state", "a1b93dcf793b44fd7c07f2daf505954224c8989bcee721c977a77d1cd557c527"),
    ("cases[1].moves_blocked_barrier_total", "ad48ff99415b2f007dc35b7eb553fd1eb35ebfa2f2f308acd9488eeb86f71fa8"),
    ("cases[1].moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "3538e8a83831713e0d46b0059d45398d5801f40be0be5e7c87a1e07517809367"),
    ("cases[1].moves_blocked_total_by_cause", "5293725e9c575782fcca203a1c5e5790b1d9df95e2ceb9c0263928c1f85e1c5d"),
    ("cases[1].mutation_effects", "88c3fa73d9888ca945502d01c8ead1c145eb10abb927842b7c8ff532d597b818"),
    ("cases[1].mutation_outcome_summary", "2120a97cd3b017d5cf2c4c182c2ba545f52af76b6035c08ded8642e999eb4564"),
    ("cases[1].mutation_supply", "8a025142c84e719c1d730d979ce9d04e4911a66da35108fcc7072a58cfea2de5"),
    ("cases[1].mutation_value_totals_by_birth_edge_class", "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"),
    ("cases[1].mutation_value_totals_by_operator", "04a3401c1771b3ff63a6fb0e56026300548574d0559eec9ef01c7058adad05c5"),
    ("cases[1].mutational_neighborhood", "959129798e9d9cdb105d611f1bf2eed21653116167449e5166102a7a99a3cab9"),
    ("cases[1].neighborhood_read", "44037261aa2759d740d0e376bafdec9013533f3cdc7cb5f04901fa2396a47dd9"),
    ("cases[1].predation", "9ecdde608453a8db80d2a45463c02cf31564f7300761ad47972d8b9aa8f56236"),
    ("cases[1].reachable_structure_size_distribution", "8c909c8a45d92816ba24afc681113eb1570eb530df6131ac13c79d1e69697cf5"),
    ("cases[1].reproductive_success_by_cognitive_class", "d4fb070187a6f728434732b100ab42184dcbd4d57f1079118fd23fe47ee16efd"),
    ("cases[1].ring_rules", "bcf1dce7f9297d4e9ef5d2956cdc115e7292034cd8c6fe439b27d0cd0e6d30bb"),
    ("cases[1].surviving_clade_profiles", "d665effa96549e1fbf9f84c7210157f7b687b93ae0b90b1480a73fef23ed3716"),
    ("cases[1].typed_eat_share", "33ac4af3c426fa84e02f7af93d5ba56c214176cb2bfe8c16b14eed4f2b1e5c40"),
    ("cases[1].typed_eats_failed_total", "d0bca111f8628137adc4c16f123496dcdd1d590d06cb5d9acd68b39fe656fb97"),
    ("cases[1].typed_eats_total", "82230301fb82c8afdfc9fedb1118cc98b203c05b0d04e470ee24be43ae802199"),
    ("cases[2].action_attempts", "e5387b9c5023d9b4a9f2f70f4de63f2cc37d7a1ab3c4b178f074f0e073243f5a"),
    ("cases[2].avoidable_blocked_share_of_all_moves_by_reader_state", "5b30c00a1be2d8c05dd1f83281b8a8f41105ea6578cdac08865b42b7f44d7672"),
    ("cases[2].barrier_blocked_fraction_by_reader_state", "67222ec818a14684b089a7440f528a156842a2d7a2cb01a87382a88859bce673"),
    ("cases[2].blocked_move_fraction", "d71fd1b54f9e3f0c341d2dc2b68392d871278f29f07e9ace25909ba27a55348d"),
    ("cases[2].carrying", "f446e8ce3cc8dc18283a1d6f418d8e94463d0df58f277990948862d651706c37"),
    ("cases[2].construction", "894a9dec9f2f9750092a1cabf9cbb8fd845e87a8132af9ea3f1e4b95ebec7ff7"),
    ("cases[2].case", "6f8461d8425706f2964d71166c217088766c4d472c544f4e0ac25fa6b56c35ef"),
    ("cases[2].cognition", "30071fd70d34d45007b2b5fca7ef36aa069f4cedc51d2ca6238d8cf086a3bc88"),
    ("cases[2].drift_depth", "d35912a3d48e067be4b556ffe167e8f90a2405e739cd1903b1b0fc06af7ff698"),
    ("cases[2].drives", "5cd7ec83616550c18d800d13de105eb7559df1d2b7a58980b404242fa17d8e55"),
    ("cases[2].energy_flows", "ad001ac4e9d0e73e97a977511c3f9dd41172b23d2815f01ae0a373ae5471ceca"),
    ("cases[2].food_density_total", "36458e984781428804ebe4ad160ffaef9bf2334c44e166d247dc732637beaa59"),
    ("cases[2].gestation", "2c635ffd5b5e921d406844a215b778cc9f8b27a4a5906d539e855c6b7de0f6f1"),
    ("cases[2].giving", "dc9dfbd44a34a86675c8c6ebb80b4ddd82783838104680df96142b26cce80cea"),
    ("cases[2].grazed_cell_share", "f9461d3344073606ffd7f3e150f77fa91cabc5eec10768de244406e581ba1953"),
    ("cases[2].grazing_modifier_mean", "a72616d463a7c77d52a30aab00f104d1d3d73f2df0decfedc96ccc986361d1ed"),
    ("cases[2].input_use", "f18a1efbe7b47ed6dbeab966c8c4f9e3b8beb5596d24669844ce5446b6b093c5"),
    ("cases[2].mesh_dispatches_energy_exhausted_total", "5feceb66ffc86f38d952786c6d696c79c2dbc239dd4e91b46729d73a27fb57e9"),
    ("cases[2].mortality", "91159ce0e78255f4a4d48a448e5283f46cf6007ea10d721dc38bffa1d56b67c6"),
    ("cases[2].move_attempts_with_barrier_neighbor_by_reader_state", "c5b20aa3b300ffc51a23d175e25d01efbba15a1afb74c037144d08bd026b9087"),
    ("cases[2].moves_attempted_total", "09dc1bb2b25a72c6a5deecbd211750ba6f81b0bd809a2475eefcad2c11ab9091"),
    ("cases[2].moves_blocked_avoidable_by_reader_state", "1a00c4643714753c41c3da0d27d62157b9287b85ab16b7097f234f2b6ae7d26c"),
    ("cases[2].moves_blocked_barrier_total", "4a44dc15364204a80fe80e9039455cc1608281820fe2b24f1e5233ade6af1dd5"),
    ("cases[2].moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "cb221266e9cbb382506581815345a584a1a088549cefef97897afe9ffb545f43"),
    ("cases[2].moves_blocked_total_by_cause", "67c6dd4f7d150493e0927c94721175e1c4365a7f377474c43106a0e1a7b8f65d"),
    ("cases[2].mutation_effects", "04f197d7729e6f54a8fbb92319101cacf398f1d4195128dccfbef3ca7e271c3e"),
    ("cases[2].mutation_outcome_summary", "8941dbbdb63a47564873e438730014e1595175e77429b531e0f711ca87ee1a9a"),
    ("cases[2].mutation_supply", "005797c92048341d9c2bb361a738d5fe0798d7634fa2d1ffe4ac9652263298bc"),
    ("cases[2].mutation_value_totals_by_birth_edge_class", "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"),
    ("cases[2].mutation_value_totals_by_operator", "f7853fb842882765c5dcab88921eec2f04cce19e4bfe127ba36e80184dae1a10"),
    ("cases[2].mutational_neighborhood", "49555512644cbe6d8f1d07d7f144de9ec35acfb2a1f94d292784af048537a9b8"),
    ("cases[2].neighborhood_read", "f8e3a403e7b752bec21bd362c99cdc4edbee32ceec5d025b49f2e504cdfc1987"),
    ("cases[2].predation", "9ecdde608453a8db80d2a45463c02cf31564f7300761ad47972d8b9aa8f56236"),
    ("cases[2].reachable_structure_size_distribution", "a64f3255d66856c9a39bcf007539faad23b228c8107c1b43cdb514f44aca8efd"),
    ("cases[2].reproductive_success_by_cognitive_class", "fd36c4ff6e6a30a6313d5b9ea17c201e19a3f1d906a6a877306721ba0e8830e3"),
    ("cases[2].ring_rules", "41f2c391319b8e07bf875f4f6851687d78b02458090dd6d365ed203262a18aa1"),
    ("cases[2].surviving_clade_profiles", "2c62962762eeec97af22af05a410a253a1dc431453be033461f6db1e3b9ce0b3"),
    ("cases[2].typed_eat_share", "02a93bda4e2e68b510052110c367661984400806d4bae4426470d0c0ca11ab52"),
    ("cases[2].typed_eats_failed_total", "3d5812abc84c11768aa73a732c85d75dbed439188f5bb3239e9b762ea31d9862"),
    ("cases[2].typed_eats_total", "22d027cae4df59d72f3607859d9fed1e9bc4c11fed83c76b14d91ba092fdf581"),
    ("deterministic.graph_work_definition", "1d3f007229b10125cce1e6f6089410696bc4815f557e5dbcbf87fe6a8728f5f1"),
    ("deterministic.per_creature_tick", "b4447f6d96be7c7b92f4c0cc1ca16fbd9e933e2f3f2558b85edfbd13d8fbfae0"),
    ("deterministic.per_seed", "b89412e07babda48efc0d956267c580f92f0da42cb49f8a1220889a3170ea793"),
    ("deterministic.profile", "dd3f35e4c3454ff86ea2e35e375933d60c12a58ced714a10a9c03263df7a054b"),
    ("deterministic.totals", "b7a967d21c1abbb21c1001f1fe1a643b0647c64a274b2413a1949acff95b00f0"),
    ("goal_indicators.adaptive_novelty", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.births_per_100_ticks", "8d05f7f938ffd349510f291c16117c621b0f46a70777239f2cfeccc2528be51d"),
    ("goal_indicators.drift_depth", "45f46232a4e3bdaa55bc9e054a23c8cbb557da7fc7539203616c24aec11ed67f"),
    ("goal_indicators.evolutionary_activity", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.information_integration", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.learning_dependence", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.lineage_diversity", "f72a6398ea4799ef22b3b80fc6f584b444cc5381f13364ecda52452f06807168"),
    ("goal_indicators.memory_dependence", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.memory_sensitivity", "7596516f968d46673e9fdc51b24398a86b7dba3f1e08039f9eea1dabed9f2686"),
    ("goal_indicators.mutational_neighborhood", "45f46232a4e3bdaa55bc9e054a23c8cbb557da7fc7539203616c24aec11ed67f"),
    ("goal_indicators.prediction_dependence", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.reachable_structure_size_distribution", "35e2fff8b42683c51b289e54425d9a2fe82444bc33b23598b4ba2573b1f7a210"),
    ("goal_indicators.reciprocal_interaction", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.strategy_causal_distinctness", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.strategy_count", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.structural_companions", "44a5bab224f472ddc032f7137eb441019b186281b4e590df4fee8c681a1cf25d"),
    ("goal_indicators.temporal_memory_sensitivity", "5f4226793e7f143b94bc27d175180ed537f21927f8a75642885e17808532d61d"),
    ("persistence[0]", "cebd7c34fcf01a2e2409920f5ae00343de36f28aba296f20f0c2a7fec054c278"),
    ("persistence[0].last.births_total", "4ec9599fc203d176a301536c2e091a19bc852759b255bd6818810a42c5fed14a"),
    ("persistence[0].last.barrier_cells", "2c624232cdd221771294dfbb310aca000a0df6ac8b66b696d90ef06fdefb64a3"),
    ("persistence[0].last.body", "11277af58d983d23d855f9837dadd5df6fd16c44ea5341cece33b0e53a673229"),
    ("persistence[0].last.construction_counts", "301a6aa188c3b280081b5a0974c4c3ae9f53e9a2c2ed7750fcfdafdd1cc1256e"),
    ("persistence[0].last.bundles", "7a9abf6be391f42936cea5b3e12b9854aca87145fb5bc310f0dc637a2a38593c"),
    ("persistence[0].last.capacity", "349a30940192fef1c3ca99933d17e95171ddb67f483d539988af3b26e05f3f61"),
    ("persistence[0].last.food_density_total", "1df5c879b0866c22727ca378d24adf80fb2c6016d4228900076178233754aabb"),
    ("persistence[0].last.grazed_cell_share", "5e76fc6aae5b777f9e24a0b46d3c1b19b756cc30cff78aa43e5f91c92469e2be"),
    ("persistence[0].last.grazing_modifier_mean", "ee2198a948cf3809da8a5dfd0484fa818dc079fbd92c6b6ab4884b0368dcff15"),
    ("persistence[0].last.mean_energy", "e01a981b59b3f628da3ad0e2b733ac820803aba5738f71ac1e5a337b4ed9c580"),
    ("persistence[0].last.mean_generation", "2c49f125f31c722f42b406374f87c666c3b3bc770f723ee792ab7151839a13fc"),
    ("persistence[0].last.mean_genome_size", "7965fb718839acc76400a532517fc2dc24bfd1e83214177fd499aa039324967f"),
    ("persistence[0].last.mean_mesh_nodes", "4f4f36ddaf398adf4b9c05aa93dc0a34c7c9f49e78135a7e92f96d6dda00661a"),
    ("persistence[0].last.mean_wired_sinks", "46f887585098a081986f44b007e60649f48712cc37c8720262efc40baf05d706"),
    ("persistence[0].last.move_attempts_with_barrier_neighbor_by_reader_state", "4d1106ae1bb1ddf2801050c5c431d2398dbc73e1f5c6ab1a58d9446a57b3910a"),
    ("persistence[0].last.moves_attempted_total", "9e645831962e43f534afd60532328ba5ab4eefea6e73765fb9690e4d395112f8"),
    ("persistence[0].last.moves_blocked_avoidable_by_reader_state", "2ff1a178b1066d02a94de5b0b47fd1687c71139545bd05b85da255a717aff3bc"),
    ("persistence[0].last.moves_blocked_barrier_total", "3fdba35f04dc8c462986c992bcf875546257113072a909c162f7e470e581e278"),
    ("persistence[0].last.moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "c27b7f37e9fc1c512d9e576182a81e02e78a9383ce3bee0ec4234b1d12c50f66"),
    ("persistence[0].last.moves_blocked_total_by_cause", "6337a552df2e49c01441a7307ea48e1517ae5143f4f8dc48dbdbf73114e3047d"),
    ("persistence[0].last.occupancy_grid", "5b51a6709765ac21f3b98c14351ce5060d261d6cc8ea37e3d90b819b8f284c4b"),
    ("persistence[0].last.plasticity_census", "a6277b62ab73578c2a4184f71030edb38f2db26f6ffbc5fcafb8f128cb166f8a"),
    ("persistence[0].last.population", "e29c9c180c6279b0b02abd6a1801c7c04082cf486ec027aa13515e4f3884bb6b"),
    ("persistence[0].last.sensor_census", "bccfd2d90172e1abb2e737e5872bf3025840466714276113be7f8dfe06adf322"),
    ("persistence[0].last.shannon_entropy_nats", "6122f273abde4e135b41dc1a7d4358b7823665370eeea9af56b56239bf2cb668"),
    ("persistence[0].last.shares", "66e281905f64f7ed93e899b0279e1adb80fb7846255c410ae92c2c4e2627c556"),
    ("persistence[0].last.signals", "b59d27c2a6ebf4b876a549fce218522a28aab6cffe589bff8409144a439f79f1"),
    ("persistence[0].last.surviving_founder_clade_count", "f5ca38f748a1d6eaf726b8a42fb575c3c71f1864a8143301782de13da2d9202b"),
    ("persistence[0].last.tick", "811786ad1ae74adfdd20dd0372abaaebc6246e343aebd01da0bfc4c02bf0106c"),
    ("persistence[0].last.typed_eats_total", "31cf40d110f5a53c4b636315169a5af3d4a45c59be2f052baaee5af3169c7cd9"),
    ("persistence[0].samples", "48f74fa99f4d030336250c0ef50f51a2371e3d153551a54a5ee0b9ff6b912296"),
    ("persistence[1]", "0cb6a2a4d37de66ebef7fdc72487889a68bc72d922f4913d825196957de2128b"),
    ("persistence[1].last.births_total", "e29c9c180c6279b0b02abd6a1801c7c04082cf486ec027aa13515e4f3884bb6b"),
    ("persistence[1].last.barrier_cells", "07bed92aab16ecdd9c886a79e44f0c0b02d70c746c593eaa3b8acf24e687bcd8"),
    ("persistence[1].last.body", "478199089bddca35c213cdf21214a35d5580c24a3b6e7b366061443517e31e49"),
    ("persistence[1].last.construction_counts", "301a6aa188c3b280081b5a0974c4c3ae9f53e9a2c2ed7750fcfdafdd1cc1256e"),
    ("persistence[1].last.bundles", "f9486feb69a7727e2c82d0c89cb1836f4345caaee6b79cb9752355883ba66ecb"),
    ("persistence[1].last.capacity", "ae5d08cf4f40b6f4a099de1a3fb1610b9d2306338b80ffc324dd37fdb3680fcb"),
    ("persistence[1].last.food_density_total", "8bf8b351bdc4f61509dd40016fee6ad29c11da7c0f0be1b45bc7300cdcae4ae9"),
    ("persistence[1].last.grazed_cell_share", "acb703f8a64306d4bf355233fd00707f3714b20248ec21b3c272d9a7f3e9a233"),
    ("persistence[1].last.grazing_modifier_mean", "ae6c2f851a2a1c77ab0446ee848fd13811373add2738bfaca0b2ac6c52240577"),
    ("persistence[1].last.mean_energy", "45947ddfbaa16f4d266d6fbda952272b3155230cca7b5446a474a1348a0aa2ae"),
    ("persistence[1].last.mean_generation", "daac24f2c0012bf3eda2c39297c7ed1941129a41c2797dfe9a98388d93af1762"),
    ("persistence[1].last.mean_genome_size", "dd116ba5e3096201ee12efc30beaed6e273524a29365889a6a066d98499daa5a"),
    ("persistence[1].last.mean_mesh_nodes", "a011ef167bfcff85a8ba4d196c1ea4a4625b89e498781c2ea5b75d932404f87c"),
    ("persistence[1].last.mean_wired_sinks", "3843133ccfd00fbf4dcba46dbe51712b4415f1324e13621deada59ab4fb20faa"),
    ("persistence[1].last.move_attempts_with_barrier_neighbor_by_reader_state", "d64bec16e6e7070df48b56cdb7afd0390bc4d7680a46d9209c25577055078816"),
    ("persistence[1].last.moves_attempted_total", "bc83cbb2d6dcba934deedb695609dd3ae689a72b210a8f1b86f6b1bc4c68d348"),
    ("persistence[1].last.moves_blocked_avoidable_by_reader_state", "a1b93dcf793b44fd7c07f2daf505954224c8989bcee721c977a77d1cd557c527"),
    ("persistence[1].last.moves_blocked_barrier_total", "ad48ff99415b2f007dc35b7eb553fd1eb35ebfa2f2f308acd9488eeb86f71fa8"),
    ("persistence[1].last.moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "3538e8a83831713e0d46b0059d45398d5801f40be0be5e7c87a1e07517809367"),
    ("persistence[1].last.moves_blocked_total_by_cause", "5293725e9c575782fcca203a1c5e5790b1d9df95e2ceb9c0263928c1f85e1c5d"),
    ("persistence[1].last.occupancy_grid", "00cd737865a8fa5c270c93e9f70e17bbe128d591db5e68019ee6e421062be05c"),
    ("persistence[1].last.plasticity_census", "f032bc8ba5c2bd1a810394c6efe22ee136222dfb068da363476cda1c069fa7a3"),
    ("persistence[1].last.population", "670671cd97404156226e507973f2ab8330d3022ca96e0c93bdbdb320c41adcaf"),
    ("persistence[1].last.sensor_census", "c13a9ec9bda5084051daa8136aaf145b993a7b0bd8ea692f95d0c7f382089a8a"),
    ("persistence[1].last.shannon_entropy_nats", "0cf0bb673803c420c21ce7570ba9a2939827eb792c915f4f7843a3bb58c90d75"),
    ("persistence[1].last.shares", "52dc3101e0591a9a5181f647e3a17567268f2acc3b57a138b8d44736736328d4"),
    ("persistence[1].last.signals", "77c5170d95c62aacde816078e01870e1381dca5bb90b45da9a379ba82609383f"),
    ("persistence[1].last.surviving_founder_clade_count", "9400f1b21cb527d7fa3d3eabba93557a18ebe7a2ca4e471cfe5e4c5b4ca7f767"),
    ("persistence[1].last.tick", "811786ad1ae74adfdd20dd0372abaaebc6246e343aebd01da0bfc4c02bf0106c"),
    ("persistence[1].last.typed_eats_total", "82230301fb82c8afdfc9fedb1118cc98b203c05b0d04e470ee24be43ae802199"),
    ("persistence[1].samples", "cae669c91f2bd560c8d4f9e5b0be9e1814524b05ba92758f2db140307fe33720"),
    ("persistence[2]", "7f7bf99920eff93a053b59c81a43678e94fda1865f4fea327113e82cb46d1fd3"),
    ("persistence[2].last.births_total", "811786ad1ae74adfdd20dd0372abaaebc6246e343aebd01da0bfc4c02bf0106c"),
    ("persistence[2].last.barrier_cells", "7f2253d7e228b22a08bda1f09c516f6fead81df6536eb02fa991a34bb38d9be8"),
    ("persistence[2].last.body", "fd3932e86c96666044eeeca4efc682a27fc87695e73caaf35f9750fb958169b8"),
    ("persistence[2].last.construction_counts", "301a6aa188c3b280081b5a0974c4c3ae9f53e9a2c2ed7750fcfdafdd1cc1256e"),
    ("persistence[2].last.bundles", "5f9e3b01b11b6166e966cfd9bbf80f4887080afcaea49ac4476350bb18017c29"),
    ("persistence[2].last.capacity", "5bf45c162a45e2a2e45142c7ee2d8c4b7106c1e7f5f5f1a77dac7d604eb68254"),
    ("persistence[2].last.food_density_total", "36458e984781428804ebe4ad160ffaef9bf2334c44e166d247dc732637beaa59"),
    ("persistence[2].last.grazed_cell_share", "f9461d3344073606ffd7f3e150f77fa91cabc5eec10768de244406e581ba1953"),
    ("persistence[2].last.grazing_modifier_mean", "a72616d463a7c77d52a30aab00f104d1d3d73f2df0decfedc96ccc986361d1ed"),
    ("persistence[2].last.mean_energy", "680949e3b39cc576f505567129934f7fccaad41b4445f9d31820232e4db89a15"),
    ("persistence[2].last.mean_generation", "d6621e79b2d95f7583e93f3670e6302c51d951f32365139a937120cc91809406"),
    ("persistence[2].last.mean_genome_size", "528207f0ac481633f04ba336782de31b0412cb1f72603863e27c829ebf9220b2"),
    ("persistence[2].last.mean_mesh_nodes", "54963a9c872e33387d993a465c10959dd89f6a71161e6920396ebc63196fbcd6"),
    ("persistence[2].last.mean_wired_sinks", "44d2c9198963ad532f210456337786ac715294b3ca34e9c9a445ada9bbe5c38f"),
    ("persistence[2].last.move_attempts_with_barrier_neighbor_by_reader_state", "c5b20aa3b300ffc51a23d175e25d01efbba15a1afb74c037144d08bd026b9087"),
    ("persistence[2].last.moves_attempted_total", "09dc1bb2b25a72c6a5deecbd211750ba6f81b0bd809a2475eefcad2c11ab9091"),
    ("persistence[2].last.moves_blocked_avoidable_by_reader_state", "1a00c4643714753c41c3da0d27d62157b9287b85ab16b7097f234f2b6ae7d26c"),
    ("persistence[2].last.moves_blocked_barrier_total", "4a44dc15364204a80fe80e9039455cc1608281820fe2b24f1e5233ade6af1dd5"),
    ("persistence[2].last.moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "cb221266e9cbb382506581815345a584a1a088549cefef97897afe9ffb545f43"),
    ("persistence[2].last.moves_blocked_total_by_cause", "67c6dd4f7d150493e0927c94721175e1c4365a7f377474c43106a0e1a7b8f65d"),
    ("persistence[2].last.occupancy_grid", "40f585e448bdae579760de3982df11d5bae629da6d6da53ff3ff6b92500fca4c"),
    ("persistence[2].last.plasticity_census", "4166a96c72b1af3f93d876735db809f07966b2948b4705a97ef3b6cd9b5b0726"),
    ("persistence[2].last.population", "31489056e0916d59fe3add79e63f095af3ffb81604691f21cad442a85c7be617"),
    ("persistence[2].last.sensor_census", "dfbe9d443f8ea5d37d6f7d43972c48b44f3aa1e3c58e9515ae9919ad868ee0bc"),
    ("persistence[2].last.shannon_entropy_nats", "8caf1441ea1448359c406569d66c5dd24e4db8f81114d72651057161bb180547"),
    ("persistence[2].last.shares", "9a8c6358d1b6ecd3df205a0dae86c8bc7516c31f37d22e917d7d6ff72b542434"),
    ("persistence[2].last.signals", "922c9aa3e4294e36f2cfe9a4e103a058af659c3619b149b62018e5a67ad30c58"),
    ("persistence[2].last.surviving_founder_clade_count", "785f3ec7eb32f30b90cd0fcf3657d388b5ff4297f2f9716ff66e9b69c05ddd09"),
    ("persistence[2].last.tick", "811786ad1ae74adfdd20dd0372abaaebc6246e343aebd01da0bfc4c02bf0106c"),
    ("persistence[2].last.typed_eats_total", "22d027cae4df59d72f3607859d9fed1e9bc4c11fed83c76b14d91ba092fdf581"),
    ("persistence[2].samples", "527debfed05a496bd3bd8601f021db639eaef0e91c2a9f4018741bdbcf55fe0a"),
];

// ── Crafted population: bundles, plastic edges, pending births ──────────────

use v3_core::config::SimulationConfig;
use v3_core::contracts::votes::{DirectedVoteKind, VoteSink};
use v3_core::contracts::{Direction, InputReference, WorldInputKey};
use v3_core::creature::state::PendingBirth;
use v3_core::genome::cgp::{BundleBirth, BundleSource, EdgeOccurrence, EdgeSurface, Wiring};
use v3_core::genome::{BackendDef, CreatureGenome, HebbianRule, Learning};
use v3_core::simulation::Simulation;

fn crafted_config() -> SimulationConfig {
    let mut config = SimulationConfig::default();
    config.world.width = 32;
    config.world.height = 32;
    config.population.initial_creatures = 12;
    config
}

/// Founder `index` edited: a `Ring` and a `Plain` bundle (0, 3, 6, 9), a
/// `DirectionPair` and a `Plain` bundle (1, 4, 7, 10), plastic sink edges
/// (2, 5, 8, 11), each on the founder's Graph node.
fn craft(index: usize, genome: &mut CreatureGenome, config: &SimulationConfig) {
    let context = config.sensor_context(config.world.food.types.len());
    let mut node = genome
        .nodes_mut()
        .find(|node| matches!(node.backend_def(), BackendDef::Graph(_)))
        .expect("the founder carries a Graph node");
    let scale = 0.25 * (index as f32 + 1.0) * if index.is_multiple_of(2) { 1.0 } else { -1.0 };
    match index % 3 {
        0 => {
            node.add_sensor(
                InputReference::World(WorldInputKey::NeighborBarrierRing),
                &[BundleBirth {
                    field_set: 0,
                    wiring: Wiring::Ring {
                        kind: DirectedVoteKind::Move,
                        offset: (index % 8) as u8,
                    },
                    scale,
                }],
                &context,
            )
            .expect("a ring sensor");
            node.add_bundle(
                BundleSource::Memory { previous: false },
                BundleBirth {
                    field_set: 0,
                    wiring: Wiring::Plain {
                        sink: VoteSink::Eat,
                    },
                    scale: if index == 0 { 0.0 } else { scale },
                },
                &context,
            )
            .expect("a memory bundle");
        }
        1 => {
            let area = InputReference::World(WorldInputKey::AreaBarrierSummary);
            let BackendDef::Graph(_def) = node.backend_def() else {
                unreachable!("a Graph node");
            };
            let births: Vec<BundleBirth> =
                v3_core::contracts::SensorDescriptor::of(&area, &context)
                    .field_sets()
                    .enumerate()
                    .map(|(field_set, set)| {
                        let plans = v3_core::genome::cgp::plans(&set);
                        BundleBirth {
                            field_set: field_set as u8,
                            wiring: plans[index % plans.len()],
                            scale,
                        }
                    })
                    .collect();
            node.add_sensor(area, &births, &context)
                .expect("an area summary sensor");
        }
        _ => {
            let BackendDef::Graph(def) = node.backend_edit().1 else {
                unreachable!("a Graph node");
            };
            for sink in 0..def.output_sinks().len() {
                let occurrence = EdgeOccurrence {
                    surface: EdgeSurface::SinkInput(sink),
                    index: 0,
                };
                if !def.output_sinks()[sink].inputs.is_empty() && def.can_learn(occurrence) {
                    def.edge_mut(occurrence).set_learning(Some(Learning {
                        rule: HebbianRule::Classic,
                        learning_rate: 0.1,
                        weight_clamp: 5.0,
                        lamarckian: sink % 2 == 0,
                        modulation: None,
                        retention: 1.0,
                    }));
                }
            }
        }
    }
}

/// Twelve crafted founders run eight ticks, then four creatures given a
/// pending litter of distinct energy.
fn crafted_simulation() -> Simulation {
    let config = crafted_config();
    let edit_config = config.clone();
    let mut sim = v3_core::simulation::seeding::seed_simulation_with_founder_genomes(
        config,
        13,
        |index, genome| craft(index, genome, &edit_config),
    );
    for _ in 0..8 {
        v3_core::simulation::run_tick(&mut sim, &mut None);
    }
    for (creature, litter_energy) in sim.creatures.values_mut().zip([1.5_f32, 2.25, 0.1, 7.0]) {
        creature.pending_birth = Some(PendingBirth {
            direction: Direction::N,
            litter_energy,
            deliver_tick: 99,
        });
    }
    sim
}

/// The sample a run records at `sim`'s tick, built the way the benchmark
/// run builds it.
fn sample(sim: &Simulation) -> Value {
    use super::tracking::{PersistenceAccumulator, SampleBlocks, WorldTracking};
    let population = sim.creatures.len() as u64;
    let mut accumulator = PersistenceAccumulator::new(sim.tick, population);
    accumulator.observe(
        sim.tick,
        population,
        sim.stats.reproduction_actions_spawned_total,
        || SampleBlocks::observe(sim),
        || WorldTracking::observe(sim),
    );
    serde_json::to_value(accumulator.finish(0)).expect("a persistence row serializes")
}

fn json(value: &impl serde::Serialize) -> Value {
    serde_json::to_value(value).expect("a pinned block serializes")
}

fn crafted_blocks(sim: &Simulation) -> BTreeMap<String, Value> {
    use super::indicators::{
        evolved_neighborhood_for_seed, generation_distribution, lineage_diversity,
        memory_sensitivity, neighborhood_read_for_seed, structural_companions_census,
        structure_size_distribution, temporal_memory_sensitivity,
    };
    use super::tracking::WorldTracking;
    use v3_core::neighborhood::{Battery, EvalContext};
    let mut blocks = BTreeMap::new();
    blocks.insert("sample".to_string(), sample(sim));
    let terminal = json(&WorldTracking::observe(sim).with_transferred_counters(sim));
    for key in ["gestation", "surviving_clade_profiles"] {
        blocks.insert(key.to_string(), terminal[key].clone());
    }
    blocks.insert(
        "lineage_diversity".into(),
        json(&lineage_diversity(
            5,
            sim.creatures.values().map(|c| c.lineage_id),
        )),
    );
    blocks.insert(
        "structural_companions".into(),
        json(&structural_companions_census(
            5,
            sim.creatures.values().map(|c| c.genome()),
        )),
    );
    blocks.insert(
        "memory_sensitivity".into(),
        json(&memory_sensitivity(
            5,
            &v3_core::simulation::observe_final_actions(sim),
        )),
    );
    blocks.insert(
        "temporal_memory_sensitivity".into(),
        json(&temporal_memory_sensitivity(5, sim)),
    );
    blocks.insert(
        "generation_distribution".into(),
        json(&generation_distribution(
            sim.creatures.values().map(|c| c.generation).collect(),
        )),
    );
    blocks.insert(
        "structure_size_distribution".into(),
        json(&structure_size_distribution(
            sim.creatures
                .values()
                .map(|c| v3_core::genome::analysis::functional_complexity(c.genome()))
                .collect(),
        )),
    );
    let battery = Battery::generate(sim.config.world.food.types.len());
    let context = EvalContext::from_config(&sim.config);
    let sizes = pin_params().neighborhood;
    blocks.insert(
        "evolved_neighborhood".into(),
        json(&evolved_neighborhood_for_seed(
            5,
            sim,
            &battery,
            &sim.config.mutation,
            &context,
            sizes,
        )),
    );
    let (read, exposure) =
        neighborhood_read_for_seed(5, sim, &battery, &sim.config.mutation, &context, sizes);
    blocks.insert("neighborhood_read".into(), json(&read));
    blocks.insert(
        "read_exposure".into(),
        Value::String(format!("{exposure:?}")),
    );
    let cohort = super::mutation_effects::selected_cohort(
        5,
        sim,
        3,
        v3_core::neighborhood::mutation_effects::Sizes {
            parents: 2,
            ..Default::default()
        },
    );
    blocks.insert(
        "selected_cohort".into(),
        Value::String(format!("{cohort:?}")),
    );
    blocks.insert(
        "tick_sample".into(),
        json(&crate::build_tick_sample(sim, sim.tick)),
    );
    blocks
}

fn print_pins(tag: &str, blocks: &BTreeMap<String, Value>) {
    for (key, value) in blocks {
        println!("PIN {tag} (\"{key}\", \"{}\"),", digest(value));
    }
}

// WORKAROUND(T30.F27): seeded results should be bit-identical on every host.
// Today core's transcendental math calls the host's libm, so this fixture's
// energies differ in the last digit off macOS, where the pins were taken.
#[test]
#[cfg_attr(not(target_os = "macos"), ignore)]
fn every_crafted_population_census_keeps_its_pre_move_value() {
    let sim = crafted_simulation();
    let blocks = crafted_blocks(&sim);
    print_pins("CRAFTED", &blocks);
    assert_pins(&blocks, CRAFTED_PINS);
}

#[rustfmt::skip]
const CRAFTED_PINS: &[(&str, &str)] = &[
    ("evolved_neighborhood", "f28ef46fca722dcf3d943a45d1912c25ab80fb3d84f60c243735cf5dccca4f08"),
    ("generation_distribution", "78759ebefd64bbe86da1a6b58e7a8b33839485ef7abbce24ad6b921e13ecb53b"),
    ("gestation", "5b3476658aae17b52c06058aafecc99b1a800b609d634211ab067762fa6fe523"),
    ("lineage_diversity", "87f75640c8fa7b1e176769020468016568dd14c5aaddd1c13a57584e60d0bbae"),
    ("memory_sensitivity", "eca8c579acc0cae4a9830ad20d9bb232e13d0d2528b8994799ce51499563544d"),
    ("neighborhood_read", "2ecd6dbe789e4c1114f337b9e74f5b6fe82d33e3b8b74319b9fbcd6afa27984e"),
    ("read_exposure", "4cbee6c66999823ccd216ddbb8ad295d5bc046066743d0ae02890ed8d42657f3"),
    ("sample", "67646b621246de8ef935f3088ca74cc2a83256c9570d3c0c5f6ee1b20c426659"),
    ("selected_cohort", "94471680754e47bd5d4723b4adce03536031e8ac67817fef7637af0405dec278"),
    ("structural_companions", "0d14ef19eab906849017dd376c209ed6449e708aadf1f2a009d28e7e225239e1"),
    ("structure_size_distribution", "955569fe046d3bd5d9dea73b80e1a52040a8732fc21c6d10a606aab35eed773b"),
    ("surviving_clade_profiles", "7df7c11db40dca678f6585a53775f5448c49e5d1b22e782c6ee013a4b43868f8"),
    ("temporal_memory_sensitivity", "3002c136b4696ac26c28b51528345f3dc580a3f477d83e4be3d64c72179e7bd4"),
    ("tick_sample", "c1c49e26cc9734cc1f5216fd33afe354ac902b2ab14f7225d470a2f0db949e8d"),
];

/// The extinct population: an empty world's sample and tick sample.
#[test]
fn an_extinct_population_keeps_its_pre_move_values() {
    let mut config = crafted_config();
    config.population.initial_creatures = 0;
    let sim = v3_core::simulation::seed_simulation(config, 13);
    let mut blocks = BTreeMap::new();
    blocks.insert("sample".to_string(), sample(&sim));
    blocks.insert(
        "tick_sample".to_string(),
        json(&crate::build_tick_sample(&sim, sim.tick)),
    );
    print_pins("EXTINCT", &blocks);
    assert_pins(&blocks, EXTINCT_PINS);
}

#[rustfmt::skip]
const EXTINCT_PINS: &[(&str, &str)] = &[
    ("sample", "4dd8e70699f897d511a0b491137cf66209b52472643c721f4ae452b978105b25"),
    ("tick_sample", "38da697af978ecb492e4d884143e9484552d7e65e4be3cd62851c2ea777c10a6"),
];

/// The NDJSON stream of a short run: `run_started`, every `tick_sample`
/// and `run_completed`, each line in sorted-key form.
#[test]
fn the_ndjson_stream_keeps_its_pre_move_values() {
    let mut config = crafted_config();
    config.population.initial_creatures = 24;
    let mut out = Vec::new();
    crate::run_simulation(config, 17, 30, 10, &mut out).expect("a run");
    let lines: Vec<Value> = String::from_utf8(out)
        .expect("UTF-8")
        .lines()
        .map(|line| serde_json::from_str(line).expect("a JSON line"))
        .collect();
    let mut blocks = BTreeMap::new();
    blocks.insert("stream".to_string(), Value::Array(lines));
    print_pins("NDJSON", &blocks);
    assert_pins(&blocks, NDJSON_PINS);
}

#[rustfmt::skip]
const NDJSON_PINS: &[(&str, &str)] = &[(
    "stream",
    "6a997c3a26429dc57ee2125bb3152680f9d922ca9bfafa71c83e6ee4d024f806",
)];

/// The bundle census over chosen reachable sets: every node reachable, none
/// reachable, and every node but the founder Graph node (index 0).
#[test]
fn the_bundle_census_keeps_its_pre_move_value_on_any_reachable_set() {
    let sim = crafted_simulation();
    let mut blocks = BTreeMap::new();
    let all: Vec<Vec<usize>> = sim
        .creatures
        .values()
        .map(|c| (0..c.genome().nodes().len()).collect())
        .collect();
    for (name, reachable) in [
        ("all", all.clone()),
        ("none", all.iter().map(|_| Vec::new()).collect()),
        (
            "graph_unreachable",
            all.iter().map(|nodes| nodes[1..].to_vec()).collect(),
        ),
    ] {
        let census = super::bundles::Bundles::census(
            sim.creatures
                .values()
                .zip(&reachable)
                .map(|(c, reachable)| (c.genome(), reachable.as_slice(), None)),
            &sim.stats.bundles_created_total,
        );
        blocks.insert(name.to_string(), json(&census));
    }
    print_pins("BUNDLE", &blocks);
    assert_pins(&blocks, BUNDLE_PINS);
}

#[rustfmt::skip]
const BUNDLE_PINS: &[(&str, &str)] = &[
    ("all", "5e28990f600967bc9238eac17fa98e18653cc3756278ac3d30357a55f615aab3"),
    ("graph_unreachable", "04100bd0151e1eeebb61d84b405983079c229d9276c105f476a689bb84c7e3a6"),
    ("none", "04100bd0151e1eeebb61d84b405983079c229d9276c105f476a689bb84c7e3a6"),
];
