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
    ("cases[0].input_use", "cedcd4d9a7120ffa62057e2bc9d48107af3a855fba4c6e8eb029fdb240a47ead"),
    ("cases[0].mesh_dispatches_energy_exhausted_total", "5feceb66ffc86f38d952786c6d696c79c2dbc239dd4e91b46729d73a27fb57e9"),
    ("cases[0].mortality", "1af97c99e89dad4f68b2414254426bd9e6cc2d0c0766de130b947644f6e28f3f"),
    ("cases[0].move_attempts_with_barrier_neighbor_by_reader_state", "4d1106ae1bb1ddf2801050c5c431d2398dbc73e1f5c6ab1a58d9446a57b3910a"),
    ("cases[0].moves_attempted_total", "9e645831962e43f534afd60532328ba5ab4eefea6e73765fb9690e4d395112f8"),
    ("cases[0].moves_blocked_avoidable_by_reader_state", "2ff1a178b1066d02a94de5b0b47fd1687c71139545bd05b85da255a717aff3bc"),
    ("cases[0].moves_blocked_barrier_total", "3fdba35f04dc8c462986c992bcf875546257113072a909c162f7e470e581e278"),
    ("cases[0].moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "c27b7f37e9fc1c512d9e576182a81e02e78a9383ce3bee0ec4234b1d12c50f66"),
    ("cases[0].moves_blocked_total_by_cause", "6337a552df2e49c01441a7307ea48e1517ae5143f4f8dc48dbdbf73114e3047d"),
    ("cases[0].mutation_effects", "2952fa81a90266ff75533f369c94b8f45c100235c6650756f7c266a12d5844de"),
    ("cases[0].mutation_outcome_summary", "b38742bcaec0a8011d1900f009f3e26a8797c07a7dead01cf375253f22fc20e1"),
    ("cases[0].mutation_supply", "a5a0813007f4fef295a4577ce15529879c5c5cdf5e8205df02834c6355052f59"),
    ("cases[0].mutation_value_totals_by_birth_edge_class", "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"),
    ("cases[0].mutation_value_totals_by_operator", "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"),
    ("cases[0].mutational_neighborhood", "2c58ea57ecdf2314abfe1d7d8930a0a5b1960ce789c696f2d7c327c004842dbf"),
    ("cases[0].neighborhood_read", "165ff288499d21551229e9c679197579f18740aadbedb9b684ab1b510b892109"),
    ("cases[0].predation", "9ecdde608453a8db80d2a45463c02cf31564f7300761ad47972d8b9aa8f56236"),
    ("cases[0].reachable_structure_size_distribution", "b4b420cf223870c33f61a99e4666e8ecdeeccb9d25773ca5480e87bb0481e8aa"),
    ("cases[0].reproductive_success_by_cognitive_class", "72d36bd8625b42ef6d070e52cd36d094d39a568139ec2400890fa9facb7ea5c0"),
    ("cases[0].ring_rules", "511f883e7a3f62ab636cad8ff1af2ead0574f487d16635dc10ed7fc531c6bd29"),
    ("cases[0].surviving_clade_profiles", "1984894a962d20a94cca941bd6e2ce08e982153444cdae1d52accd47175e60d3"),
    ("cases[0].typed_eat_share", "02a93bda4e2e68b510052110c367661984400806d4bae4426470d0c0ca11ab52"),
    ("cases[0].typed_eats_failed_total", "3d5812abc84c11768aa73a732c85d75dbed439188f5bb3239e9b762ea31d9862"),
    ("cases[0].typed_eats_total", "31cf40d110f5a53c4b636315169a5af3d4a45c59be2f052baaee5af3169c7cd9"),
    ("cases[1].action_attempts", "061c3703aaf09872242818681e5a57eb17d356aa1afdb92bc1760971ec92564e"),
    ("cases[1].avoidable_blocked_share_of_all_moves_by_reader_state", "8ea86887c0740085892c0de7661873cd2580092c5d04a905653ddffa6f970809"),
    ("cases[1].barrier_blocked_fraction_by_reader_state", "94c14130afa92b445a66af0bb919b1301e9adbbb5b26dc4182dfc4ec937207f4"),
    ("cases[1].blocked_move_fraction", "0f95633d86cf603dd9728e33909f347f03f2bc3520f44f96f29c442deaa76d75"),
    ("cases[1].carrying", "8fa3b19303103cb324a8bfc7ff3a095d9aae4c8d84e0dabc9ed10f987a477081"),
    ("cases[1].construction", "381bb34b6a9ed7a9a0553faeb5b04bd22b48a50a6f3ce8faa4afdca2c69f4f6f"),
    ("cases[1].case", "cd7e25c5b928741b02eb4f7f9ea6116cfb1a1d4edf259fd103349390cc6c5f36"),
    ("cases[1].cognition", "81dd181792f1209310f9223771ba20e2afb7893330e9d8e57d781ad317f0627a"),
    ("cases[1].drift_depth", "feef28e33963dc58ac31cb082be3551129f730d0f96943b1b22b61691dfa6591"),
    ("cases[1].drives", "4884718cfe277bfaad0d66994cf7bf9a622bd6ec6b93916aa076fc87e4f1ada4"),
    ("cases[1].energy_flows", "6083d9318c59cb8aba742efb8056048eb28734649a403a4d434d8a7c02e7574c"),
    ("cases[1].food_density_total", "7bc8006eb83abe75e5b5e46070cfcfc10f1593e7fb17bf2fa07b9737cb45bd8e"),
    ("cases[1].gestation", "503811187628158df1b4693bcde20a1b2e99a12ea67c6ccec774b5e6a7515377"),
    ("cases[1].giving", "dc9dfbd44a34a86675c8c6ebb80b4ddd82783838104680df96142b26cce80cea"),
    ("cases[1].grazed_cell_share", "acb703f8a64306d4bf355233fd00707f3714b20248ec21b3c272d9a7f3e9a233"),
    ("cases[1].grazing_modifier_mean", "f61ecd30f38d57b1f809d994f46cfb3c5382c01ce2e509d9b80b818c41ff6df4"),
    ("cases[1].input_use", "f36e925ce7510cc32e78451112392e6dce35d1795eae96fcc8fb2bb2a7bbff3c"),
    ("cases[1].mesh_dispatches_energy_exhausted_total", "5feceb66ffc86f38d952786c6d696c79c2dbc239dd4e91b46729d73a27fb57e9"),
    ("cases[1].mortality", "cb1557ffa43d8eec2cf164d44e575ae733dc4b05e8b85d24baff8f1fced2b8b2"),
    ("cases[1].move_attempts_with_barrier_neighbor_by_reader_state", "d64bec16e6e7070df48b56cdb7afd0390bc4d7680a46d9209c25577055078816"),
    ("cases[1].moves_attempted_total", "9e6296be2bb963df7daa2b230a2a1f34b1bcd655c10fa6c1f6c05782fee95791"),
    ("cases[1].moves_blocked_avoidable_by_reader_state", "f564f9dfe7f01ca41078015fb6c5a59521c1c375ced2d57f49a69254918e46e3"),
    ("cases[1].moves_blocked_barrier_total", "e3d6c4d4599e00882384ca981ee287ed961fa5f3828e2adb5e9ea890ab0d0525"),
    ("cases[1].moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "1a1a5e56973085159434ef0d823b60502cc389af5111995a0ff9e5311e52731a"),
    ("cases[1].moves_blocked_total_by_cause", "f296b7c0d21d0b4984a4b2b9cc4282a63f8bdb7d8e3ae33a6e0c70eeeb924b4f"),
    ("cases[1].mutation_effects", "5aefbe28319710cbd74ddafb112be302b5d84244deaff57471d77f3773b33bdd"),
    ("cases[1].mutation_outcome_summary", "709633c84b2e324f6106f445db54219e7f5fb86c251fcdc7e2e53c4f2f63a792"),
    ("cases[1].mutation_supply", "3ff1c7619f7e9cf1864d58417f0d94a60336c32947b119c9ed3c207e808f9922"),
    ("cases[1].mutation_value_totals_by_birth_edge_class", "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"),
    ("cases[1].mutation_value_totals_by_operator", "32ff3c4695c8bc208e6de1b3eb6e552ed091ffb808cf90f4436834ac7f2ee418"),
    ("cases[1].mutational_neighborhood", "4cafc47115a89e8abc8f88dfc88fe2bb197a9bfd8685332a7441f6baba02d935"),
    ("cases[1].neighborhood_read", "299e8291255cf7ab4fa8aecc66be7173df36b765718841f7de157adbd9a42b65"),
    ("cases[1].predation", "9ecdde608453a8db80d2a45463c02cf31564f7300761ad47972d8b9aa8f56236"),
    ("cases[1].reachable_structure_size_distribution", "e2a193feab36886f386b2e53be369654fc0a7efc0b736b69886e7884d639d386"),
    ("cases[1].reproductive_success_by_cognitive_class", "5dc4f6659caecfa5a558229d0a2141f00adf16e7fe2966938cba9118b36926d9"),
    ("cases[1].ring_rules", "bcf1dce7f9297d4e9ef5d2956cdc115e7292034cd8c6fe439b27d0cd0e6d30bb"),
    ("cases[1].surviving_clade_profiles", "93f668c88d9412c2d05aee07bfc00c83cbe6c4695a62aa61d686a2ca6997e488"),
    ("cases[1].typed_eat_share", "33ac4af3c426fa84e02f7af93d5ba56c214176cb2bfe8c16b14eed4f2b1e5c40"),
    ("cases[1].typed_eats_failed_total", "d0bca111f8628137adc4c16f123496dcdd1d590d06cb5d9acd68b39fe656fb97"),
    ("cases[1].typed_eats_total", "f4acad213519781f06709046ea1f2e3b1e7a24cac605b5abc940ae4586c7b902"),
    ("cases[2].action_attempts", "4fa98f5ec4ea383f5bd7365964f1799114e88938b4159c0853a0337b7950b50b"),
    ("cases[2].avoidable_blocked_share_of_all_moves_by_reader_state", "bf33f8d81e322b4b7fb114406c543c573fd85e3df091b00a26867fce57f25ced"),
    ("cases[2].barrier_blocked_fraction_by_reader_state", "a4aadde8545cbc42efbd6783135f5e2f83b682b08173c1ec78356160ca102900"),
    ("cases[2].blocked_move_fraction", "5afdaa5c77632545c73d321c18e991089363d3ff6bd18155161183fd5026fee6"),
    ("cases[2].carrying", "f446e8ce3cc8dc18283a1d6f418d8e94463d0df58f277990948862d651706c37"),
    ("cases[2].construction", "894a9dec9f2f9750092a1cabf9cbb8fd845e87a8132af9ea3f1e4b95ebec7ff7"),
    ("cases[2].case", "6f8461d8425706f2964d71166c217088766c4d472c544f4e0ac25fa6b56c35ef"),
    ("cases[2].cognition", "3ab607a3f243351731b0ca00918c8d7a58c7705bc07103d945d81b5b63164d3d"),
    ("cases[2].drift_depth", "d35912a3d48e067be4b556ffe167e8f90a2405e739cd1903b1b0fc06af7ff698"),
    ("cases[2].drives", "1de74d6461d5d19ea7065f0f1388f56c7b1fb2c948a973630b226039c3497b9a"),
    ("cases[2].energy_flows", "ddbac9cd911dc0c5940db03f2709f30618e03c2388c623048989b31ebc17efeb"),
    ("cases[2].food_density_total", "bf0c94902bfd2698fcadcfe54289e46f70ac7fbf897e137d124ceff2681ec95f"),
    ("cases[2].gestation", "09b0760da1da76c164db2b4b646c5bb64022c2c13c6d12d56fad604c416799f5"),
    ("cases[2].giving", "dc9dfbd44a34a86675c8c6ebb80b4ddd82783838104680df96142b26cce80cea"),
    ("cases[2].grazed_cell_share", "d184cae00d008cb35c7a8706da6661a0ef4f202794a0f8eb1262c931f84828b7"),
    ("cases[2].grazing_modifier_mean", "e476aa1fbe6ab694cf68ae390ade8eecee9c8fe5a7f96096eac6481528317d49"),
    ("cases[2].input_use", "9319ad8a6db0c129d5c4378a42b34aee427364ad7f630033044401d03127fcbc"),
    ("cases[2].mesh_dispatches_energy_exhausted_total", "5feceb66ffc86f38d952786c6d696c79c2dbc239dd4e91b46729d73a27fb57e9"),
    ("cases[2].mortality", "91159ce0e78255f4a4d48a448e5283f46cf6007ea10d721dc38bffa1d56b67c6"),
    ("cases[2].move_attempts_with_barrier_neighbor_by_reader_state", "b80db82691ebc1abfd2bd64e6ccc79baa4b49c53b8d46b93c3957af62903910e"),
    ("cases[2].moves_attempted_total", "bcac371b54f59945a14aa49e2e408e5d6e4dbc59387f5d8cfc6b015d40d5bb02"),
    ("cases[2].moves_blocked_avoidable_by_reader_state", "f45311a3bdd6a3a29858a68170152e7a155fb44ca6aba000ad3fffd6846b6ad0"),
    ("cases[2].moves_blocked_barrier_total", "4a44dc15364204a80fe80e9039455cc1608281820fe2b24f1e5233ade6af1dd5"),
    ("cases[2].moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "cb221266e9cbb382506581815345a584a1a088549cefef97897afe9ffb545f43"),
    ("cases[2].moves_blocked_total_by_cause", "8bbcbabbe0dc8fc649142ec1af963f6611ea203b10e7dc66adb676331c259f23"),
    ("cases[2].mutation_effects", "8a7e2723c9e9d8f3da09dc46eee37e2efb242d4aa4d38642b33457291cd13331"),
    ("cases[2].mutation_outcome_summary", "b7d0ca266a85d10007b539600e5e0009ce36bb5f56ea83499027c704d5579757"),
    ("cases[2].mutation_supply", "d22683613cd7af2ee2f196bb8687131ca8f7433385c724fc52debd2401bffd65"),
    ("cases[2].mutation_value_totals_by_birth_edge_class", "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"),
    ("cases[2].mutation_value_totals_by_operator", "cd99441061e6d8a4e53564f9392a645688f8a44abd3b945e680d439437a3c02f"),
    ("cases[2].mutational_neighborhood", "9c743a5f8e77b06a8f61e1e12d54b576f20f11837c099aef5aad7ab624d13056"),
    ("cases[2].neighborhood_read", "aa30f51c643c3a4a82f8a3550df346f3f2089dbd2a5db870e9f6552dc327055f"),
    ("cases[2].predation", "9ecdde608453a8db80d2a45463c02cf31564f7300761ad47972d8b9aa8f56236"),
    ("cases[2].reachable_structure_size_distribution", "f58b804016154d209af957f91c7b2890247b15a9412ab9c4a3834206851c86c5"),
    ("cases[2].reproductive_success_by_cognitive_class", "fd36c4ff6e6a30a6313d5b9ea17c201e19a3f1d906a6a877306721ba0e8830e3"),
    ("cases[2].ring_rules", "68251712dd60a0954a79c20767dd635963f73c01cbd6b37e85a3d1d1a70f931a"),
    ("cases[2].surviving_clade_profiles", "8990ab1fd5d7b2959feb0d06b25bd9b64df186f102ff72322d5b0c64e6092f95"),
    ("cases[2].typed_eat_share", "02a93bda4e2e68b510052110c367661984400806d4bae4426470d0c0ca11ab52"),
    ("cases[2].typed_eats_failed_total", "3d5812abc84c11768aa73a732c85d75dbed439188f5bb3239e9b762ea31d9862"),
    ("cases[2].typed_eats_total", "e419f64a5ce29ad213fcbebf4c3ce81b29a691afc8f1fcc6e45340828c5bf786"),
    ("deterministic.graph_work_definition", "1d3f007229b10125cce1e6f6089410696bc4815f557e5dbcbf87fe6a8728f5f1"),
    ("deterministic.per_creature_tick", "2c2b773d15e4568b70b56c7472951cf09041b7cd16e675f52b5ceea710beb472"),
    ("deterministic.per_seed", "198a3618ddce886d28da8439cb09a9c8d36b81ac916883d8eb5ebbb84662b670"),
    ("deterministic.profile", "dd3f35e4c3454ff86ea2e35e375933d60c12a58ced714a10a9c03263df7a054b"),
    ("deterministic.totals", "e11b729bf48212c72b10140e7cbc394807ae051a133e13069c68a421424b5f71"),
    ("goal_indicators.adaptive_novelty", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.births_per_100_ticks", "67fada8b3bd5dcc6899ef8795c5d1a83f864e5e79b2d6577c61c693afca5ed4e"),
    ("goal_indicators.drift_depth", "45f46232a4e3bdaa55bc9e054a23c8cbb557da7fc7539203616c24aec11ed67f"),
    ("goal_indicators.evolutionary_activity", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.information_integration", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.learning_dependence", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.lineage_diversity", "36efb8a332cf14b15ee67237f733cff19f7f212f384fdb72036db8eb869e69e3"),
    ("goal_indicators.memory_dependence", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.memory_sensitivity", "cb812e98750e93f44264c7f23c35c61384093534313a530b4c6a1925a63ca7e0"),
    ("goal_indicators.mutational_neighborhood", "45f46232a4e3bdaa55bc9e054a23c8cbb557da7fc7539203616c24aec11ed67f"),
    ("goal_indicators.prediction_dependence", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.reachable_structure_size_distribution", "cd9b0abbff5a4c7d1c05f9e63e0d4f336dae495db2692e4962bf2010f7605e11"),
    ("goal_indicators.reciprocal_interaction", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.strategy_causal_distinctness", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.strategy_count", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.structural_companions", "dc235a4705ef0d809f0a4d9ee26921aebeae3b16ce5d9bedaa6bdaeaad475fce"),
    ("goal_indicators.temporal_memory_sensitivity", "399631b23a761ae0a5de1d0def177993f5266350201235723d1825ca00619456"),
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
    ("persistence[1]", "94dba1ad337cb693b91905446f6605ee360133fe9504552ff21e40efe48bfb73"),
    ("persistence[1].last.births_total", "eb1e33e8a81b697b75855af6bfcdbcbf7cbbde9f94962ceaec1ed8af21f5a50f"),
    ("persistence[1].last.barrier_cells", "07bed92aab16ecdd9c886a79e44f0c0b02d70c746c593eaa3b8acf24e687bcd8"),
    ("persistence[1].last.body", "9d54a4e41203b3d1bd0189746b7a5abf540d158d75dfa4241a79d6d881412048"),
    ("persistence[1].last.construction_counts", "301a6aa188c3b280081b5a0974c4c3ae9f53e9a2c2ed7750fcfdafdd1cc1256e"),
    ("persistence[1].last.bundles", "f9486feb69a7727e2c82d0c89cb1836f4345caaee6b79cb9752355883ba66ecb"),
    ("persistence[1].last.capacity", "ae5d08cf4f40b6f4a099de1a3fb1610b9d2306338b80ffc324dd37fdb3680fcb"),
    ("persistence[1].last.food_density_total", "7bc8006eb83abe75e5b5e46070cfcfc10f1593e7fb17bf2fa07b9737cb45bd8e"),
    ("persistence[1].last.grazed_cell_share", "acb703f8a64306d4bf355233fd00707f3714b20248ec21b3c272d9a7f3e9a233"),
    ("persistence[1].last.grazing_modifier_mean", "f61ecd30f38d57b1f809d994f46cfb3c5382c01ce2e509d9b80b818c41ff6df4"),
    ("persistence[1].last.mean_energy", "c0154e8808a44687df6c6e47abbcfd29e3f96c3ed1e33e663cff93faf1bc054b"),
    ("persistence[1].last.mean_generation", "907a501197fe421f9353d4a4bfb77e397d94879b67da44628f1e945125a8b372"),
    ("persistence[1].last.mean_genome_size", "d62cfa9f180b32c7d5dff2547f5425680f2782008521ca126d5a472c2121385c"),
    ("persistence[1].last.mean_mesh_nodes", "a011ef167bfcff85a8ba4d196c1ea4a4625b89e498781c2ea5b75d932404f87c"),
    ("persistence[1].last.mean_wired_sinks", "567d1dc66f99f5ec870f04de0c836b78df0063834bbfa0c461edae08215cc0ac"),
    ("persistence[1].last.move_attempts_with_barrier_neighbor_by_reader_state", "d64bec16e6e7070df48b56cdb7afd0390bc4d7680a46d9209c25577055078816"),
    ("persistence[1].last.moves_attempted_total", "9e6296be2bb963df7daa2b230a2a1f34b1bcd655c10fa6c1f6c05782fee95791"),
    ("persistence[1].last.moves_blocked_avoidable_by_reader_state", "f564f9dfe7f01ca41078015fb6c5a59521c1c375ced2d57f49a69254918e46e3"),
    ("persistence[1].last.moves_blocked_barrier_total", "e3d6c4d4599e00882384ca981ee287ed961fa5f3828e2adb5e9ea890ab0d0525"),
    ("persistence[1].last.moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "1a1a5e56973085159434ef0d823b60502cc389af5111995a0ff9e5311e52731a"),
    ("persistence[1].last.moves_blocked_total_by_cause", "f296b7c0d21d0b4984a4b2b9cc4282a63f8bdb7d8e3ae33a6e0c70eeeb924b4f"),
    ("persistence[1].last.occupancy_grid", "0228d65035f84de33cd4bb86e201269171d03665b638dc77cded75e3def02a11"),
    ("persistence[1].last.plasticity_census", "f032bc8ba5c2bd1a810394c6efe22ee136222dfb068da363476cda1c069fa7a3"),
    ("persistence[1].last.population", "670671cd97404156226e507973f2ab8330d3022ca96e0c93bdbdb320c41adcaf"),
    ("persistence[1].last.sensor_census", "f19c3738914d9898951eacdb8eb1fb073c959ba030c7ba9e5158b7528b2642e2"),
    ("persistence[1].last.shannon_entropy_nats", "5bb6fd53d90756f0ffdb702cf9e1248e0571361fec9ca1a6c1f28fa6dc80062e"),
    ("persistence[1].last.shares", "52dc3101e0591a9a5181f647e3a17567268f2acc3b57a138b8d44736736328d4"),
    ("persistence[1].last.signals", "77c5170d95c62aacde816078e01870e1381dca5bb90b45da9a379ba82609383f"),
    ("persistence[1].last.surviving_founder_clade_count", "f5ca38f748a1d6eaf726b8a42fb575c3c71f1864a8143301782de13da2d9202b"),
    ("persistence[1].last.tick", "811786ad1ae74adfdd20dd0372abaaebc6246e343aebd01da0bfc4c02bf0106c"),
    ("persistence[1].last.typed_eats_total", "f4acad213519781f06709046ea1f2e3b1e7a24cac605b5abc940ae4586c7b902"),
    ("persistence[1].samples", "cf3c9af8dcf4ea8c43b4cc0a7051790a9a580be16c0c23e1d722b8038e7c2a39"),
    ("persistence[2]", "da5a65eef717eaf32ec6b2f1d980f2824eb663f89839153d4b130b0002f66ca7"),
    ("persistence[2].last.births_total", "71ee45a3c0db9a9865f7313dd3372cf60dca6479d46261f3542eb9346e4a04d6"),
    ("persistence[2].last.barrier_cells", "7f2253d7e228b22a08bda1f09c516f6fead81df6536eb02fa991a34bb38d9be8"),
    ("persistence[2].last.body", "f8d2069e1db3f8a288bbccdc4b0a2af4ee0bfa73780717cb25884382f608f240"),
    ("persistence[2].last.construction_counts", "301a6aa188c3b280081b5a0974c4c3ae9f53e9a2c2ed7750fcfdafdd1cc1256e"),
    ("persistence[2].last.bundles", "ed7ddd006f6330c1209391df05523238faaf850e3b6f8dfca046c3d81254a024"),
    ("persistence[2].last.capacity", "7462ede7af2e3f7012b7dfc977f82793fbc9206d3db1a961fa33ab107b6a85db"),
    ("persistence[2].last.food_density_total", "bf0c94902bfd2698fcadcfe54289e46f70ac7fbf897e137d124ceff2681ec95f"),
    ("persistence[2].last.grazed_cell_share", "d184cae00d008cb35c7a8706da6661a0ef4f202794a0f8eb1262c931f84828b7"),
    ("persistence[2].last.grazing_modifier_mean", "e476aa1fbe6ab694cf68ae390ade8eecee9c8fe5a7f96096eac6481528317d49"),
    ("persistence[2].last.mean_energy", "759526d25c99811c103ad62b6650db8b7a1ec97d5de6eff096779f48a6bad0fe"),
    ("persistence[2].last.mean_generation", "5ec3e26e2260692105e68c8382a7b2373cf533fe6a3e53d47bc42a510f4ade49"),
    ("persistence[2].last.mean_genome_size", "3750362fa842a764c972efeab95793f2639b7c61b819f3cec1a0823327f46dd6"),
    ("persistence[2].last.mean_mesh_nodes", "45b767271c7afe402b235e5cfd8f7dc90c72d63de25ff4d34d59aa1597bf7843"),
    ("persistence[2].last.mean_wired_sinks", "ad29f56554112799e934a1d730551fb2d02446fe30b78906c19f72606e6ff31b"),
    ("persistence[2].last.move_attempts_with_barrier_neighbor_by_reader_state", "b80db82691ebc1abfd2bd64e6ccc79baa4b49c53b8d46b93c3957af62903910e"),
    ("persistence[2].last.moves_attempted_total", "bcac371b54f59945a14aa49e2e408e5d6e4dbc59387f5d8cfc6b015d40d5bb02"),
    ("persistence[2].last.moves_blocked_avoidable_by_reader_state", "f45311a3bdd6a3a29858a68170152e7a155fb44ca6aba000ad3fffd6846b6ad0"),
    ("persistence[2].last.moves_blocked_barrier_total", "4a44dc15364204a80fe80e9039455cc1608281820fe2b24f1e5233ade6af1dd5"),
    ("persistence[2].last.moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "cb221266e9cbb382506581815345a584a1a088549cefef97897afe9ffb545f43"),
    ("persistence[2].last.moves_blocked_total_by_cause", "8bbcbabbe0dc8fc649142ec1af963f6611ea203b10e7dc66adb676331c259f23"),
    ("persistence[2].last.occupancy_grid", "1ca904b4946e7a588ce2e4207b2d31f7490a559a83bb3868de09254cc2c08ab5"),
    ("persistence[2].last.plasticity_census", "489cd38218e4e6555f209253e6c42addc36d805ad52e4b9001afff667541730b"),
    ("persistence[2].last.population", "25fc0e7096fc653718202dc30b0c580b8ab87eac11a700cba03a7c021bc35b0c"),
    ("persistence[2].last.sensor_census", "981c279a25b95b6385c580f2a129e0f12340687bc0d9a5fefd369832dec2de93"),
    ("persistence[2].last.shannon_entropy_nats", "70409cba2cebdd486245ad92f9407b8befb2e95742ac702f59b9603b290caa39"),
    ("persistence[2].last.shares", "30a87ffa4f9bc5738389810dab219529e64896e0f345f525002f4ad35721739c"),
    ("persistence[2].last.signals", "4c1f19a1215d35dcbbb868e4354abad12c652daf0ead67cf5016ae370e1a665c"),
    ("persistence[2].last.surviving_founder_clade_count", "785f3ec7eb32f30b90cd0fcf3657d388b5ff4297f2f9716ff66e9b69c05ddd09"),
    ("persistence[2].last.tick", "811786ad1ae74adfdd20dd0372abaaebc6246e343aebd01da0bfc4c02bf0106c"),
    ("persistence[2].last.typed_eats_total", "e419f64a5ce29ad213fcbebf4c3ce81b29a691afc8f1fcc6e45340828c5bf786"),
    ("persistence[2].samples", "205f81080bb409275d214292fcde0f06b2f9a39bb0d7e9423792fdc6bdf018eb"),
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

#[test]
fn every_crafted_population_census_keeps_its_pre_move_value() {
    let sim = crafted_simulation();
    let blocks = crafted_blocks(&sim);
    print_pins("CRAFTED", &blocks);
    assert_pins(&blocks, CRAFTED_PINS);
}

#[rustfmt::skip]
const CRAFTED_PINS: &[(&str, &str)] = &[
    ("evolved_neighborhood", "50736d22a1fcadb147faed42825ad2fae6a74e8b0057aab704c014683aaa3250"),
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
    "1e2706962aab5c67d04a9ddfae1a675f6caf87979f1fbda87d998c8faf31d815",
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
