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
//! `persistence[i].last.construction_counts` pins.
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
    ("cases[0].action_attempts", "45ab01f021a5e9f8883a62a7864dec7cb3c912e11d8d7b7624bcb63128395a3d"),
    ("cases[0].avoidable_blocked_share_of_all_moves_by_reader_state", "909adce4532a08a06a2d5d7430acbabf31b898390d50c554de192c51e2012366"),
    ("cases[0].barrier_blocked_fraction_by_reader_state", "36eaae82614253375a80d7b59562d8df5b9817d8b810c8d7dc734123d944f3c6"),
    ("cases[0].blocked_move_fraction", "134ec893e059d2380c05e49ed77ffad50690063fedb063b023c4f0026f89af68"),
    ("cases[0].carrying", "f446e8ce3cc8dc18283a1d6f418d8e94463d0df58f277990948862d651706c37"),
    ("cases[0].construction", "ce8dc0494cd2fe1c8d0b2859c344267fa174b8faee0664f476978396920ca6ec"),
    ("cases[0].case", "85e091e8870396ec71fbe4614f35442cb0a2e4bd29bc4aafbfaefdfad07a635e"),
    ("cases[0].cognition", "de9cb26d09e6bbe45d3211b6c6020559a396350c61e8fd69e56bd6d4123a731a"),
    ("cases[0].drift_depth", "d35912a3d48e067be4b556ffe167e8f90a2405e739cd1903b1b0fc06af7ff698"),
    ("cases[0].drives", "4bcf68caf106f202d8ce822143d83f8bec48fa1df9f07bb5ff616a9385d2ad35"),
    ("cases[0].energy_flows", "eb875adc7beb0e05681cc44bebb90b0e5863ae7e814f0d0f30b38ef760c62375"),
    ("cases[0].food_density_total", "52dcb8003ceaf561b1efe20d8e43b1b2d6c64d4b9f6d170338b660d510ad06f5"),
    ("cases[0].gestation", "75565884ae646d403caa07ae104e9e8443f206784fb56959f0e5b07d826f9a8d"),
    ("cases[0].giving", "dc9dfbd44a34a86675c8c6ebb80b4ddd82783838104680df96142b26cce80cea"),
    ("cases[0].grazed_cell_share", "f7d51a4156b2f2ed26a80322b2b65711339ff271320a6120230d1986db8fa999"),
    ("cases[0].grazing_modifier_mean", "2fe22663c8d541b3cd532025a6aeaa35c5775562c7e4edfdfd5259f67a20dd89"),
    ("cases[0].input_use", "bcc78f6db83ffcaa90e78493200b11f336191d6c5f7e527d1145bf8e693340ca"),
    ("cases[0].mesh_dispatches_energy_exhausted_total", "5feceb66ffc86f38d952786c6d696c79c2dbc239dd4e91b46729d73a27fb57e9"),
    ("cases[0].mortality", "0e4be2712fe58a8ced29201175507ccdbef15c738dd9366b6c7cb1892540b06a"),
    ("cases[0].move_attempts_with_barrier_neighbor_by_reader_state", "08ff183bb6c41c4cc56ea9399ae9bd537ffa5a39cdd71f6b4055977f1fb73820"),
    ("cases[0].moves_attempted_total", "94ad0b5b0a595b7eaafe9404423d8543b4c8dcfc26ecffb44f6894e2ca46fd61"),
    ("cases[0].moves_blocked_avoidable_by_reader_state", "dea232d64032b1cd655a2c147f2a9765d7b3cfcfbda0ee4808005121a6cfb676"),
    ("cases[0].moves_blocked_barrier_total", "5feceb66ffc86f38d952786c6d696c79c2dbc239dd4e91b46729d73a27fb57e9"),
    ("cases[0].moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "08ff183bb6c41c4cc56ea9399ae9bd537ffa5a39cdd71f6b4055977f1fb73820"),
    ("cases[0].moves_blocked_total_by_cause", "8cbe303366b8de37c3e61ad2f98fedcf77f1a099a90f100037b0124da8e7feef"),
    ("cases[0].mutation_effects", "68e287172cfb94f1c10f9381091362de0665f225e173c91bfed2e6f39f0b6938"),
    ("cases[0].mutation_outcome_summary", "0c4c394a3158c77dcfd8c6bd06c77755b6f42915a90f4d06f27218b734d07cb1"),
    ("cases[0].mutation_supply", "f0cb834398d0e67cc332547994095792f9b585a0de7641eb1ddab6bf1bc443b6"),
    ("cases[0].mutation_value_totals_by_birth_edge_class", "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"),
    ("cases[0].mutation_value_totals_by_operator", "686bc54a2089b68ca2a3077943d38585a5ae6dfcbb67313dc13638005d6692c4"),
    ("cases[0].mutational_neighborhood", "961b1e333243bb0bb2073c192044a734e05ada84c3b320e218e1e4c0be4c8dd8"),
    ("cases[0].neighborhood_read", "469d2c86164badee1e4d92f3225a1af281a6ff4c5ec4bc67bd00d0630e1ac292"),
    ("cases[0].predation", "39ace77b93bc5c0e5e19ff75215decf8f1814496f59580fca86c1ead70b8a22e"),
    ("cases[0].reachable_structure_size_distribution", "e435112631066b568b08f41906723aa02f441875587c6cf65077511ded272248"),
    ("cases[0].reproductive_success_by_cognitive_class", "eccae5133cd3f4fca078eef42e8038f7113e4c455f8fd81dc6dc56137a7974f8"),
    ("cases[0].ring_rules", "6f2274c3c5e556b54596ab52d0466c188c1d28bec10cacf7378ececc3fe19f4c"),
    ("cases[0].surviving_clade_profiles", "072858bdfb4081640c5f5226d56a5aaef94ca17dda4cbefd96054130a2b4cf89"),
    ("cases[0].typed_eat_share", "02a93bda4e2e68b510052110c367661984400806d4bae4426470d0c0ca11ab52"),
    ("cases[0].typed_eats_failed_total", "3d5812abc84c11768aa73a732c85d75dbed439188f5bb3239e9b762ea31d9862"),
    ("cases[0].typed_eats_total", "14ecec56fe5216e14c61e0be2519ff5d38009bdadb132f759f5dad3599833cb4"),
    ("cases[1].action_attempts", "061c3703aaf09872242818681e5a57eb17d356aa1afdb92bc1760971ec92564e"),
    ("cases[1].avoidable_blocked_share_of_all_moves_by_reader_state", "8ea86887c0740085892c0de7661873cd2580092c5d04a905653ddffa6f970809"),
    ("cases[1].barrier_blocked_fraction_by_reader_state", "94c14130afa92b445a66af0bb919b1301e9adbbb5b26dc4182dfc4ec937207f4"),
    ("cases[1].blocked_move_fraction", "0f95633d86cf603dd9728e33909f347f03f2bc3520f44f96f29c442deaa76d75"),
    ("cases[1].carrying", "8fa3b19303103cb324a8bfc7ff3a095d9aae4c8d84e0dabc9ed10f987a477081"),
    ("cases[1].construction", "381bb34b6a9ed7a9a0553faeb5b04bd22b48a50a6f3ce8faa4afdca2c69f4f6f"),
    ("cases[1].case", "cd7e25c5b928741b02eb4f7f9ea6116cfb1a1d4edf259fd103349390cc6c5f36"),
    ("cases[1].cognition", "81dd181792f1209310f9223771ba20e2afb7893330e9d8e57d781ad317f0627a"),
    ("cases[1].drift_depth", "feef28e33963dc58ac31cb082be3551129f730d0f96943b1b22b61691dfa6591"),
    ("cases[1].drives", "c455e1423602fb1808fe9b0eea34422dc06e4d02320351264f577c97c4c23b85"),
    ("cases[1].energy_flows", "6083d9318c59cb8aba742efb8056048eb28734649a403a4d434d8a7c02e7574c"),
    ("cases[1].food_density_total", "7bc8006eb83abe75e5b5e46070cfcfc10f1593e7fb17bf2fa07b9737cb45bd8e"),
    ("cases[1].gestation", "503811187628158df1b4693bcde20a1b2e99a12ea67c6ccec774b5e6a7515377"),
    ("cases[1].giving", "dc9dfbd44a34a86675c8c6ebb80b4ddd82783838104680df96142b26cce80cea"),
    ("cases[1].grazed_cell_share", "acb703f8a64306d4bf355233fd00707f3714b20248ec21b3c272d9a7f3e9a233"),
    ("cases[1].grazing_modifier_mean", "f61ecd30f38d57b1f809d994f46cfb3c5382c01ce2e509d9b80b818c41ff6df4"),
    ("cases[1].input_use", "181bc5ea771737f05268f7ebc08c1857a65a3afbe5da406e534dc880b4646911"),
    ("cases[1].mesh_dispatches_energy_exhausted_total", "5feceb66ffc86f38d952786c6d696c79c2dbc239dd4e91b46729d73a27fb57e9"),
    ("cases[1].mortality", "cb1557ffa43d8eec2cf164d44e575ae733dc4b05e8b85d24baff8f1fced2b8b2"),
    ("cases[1].move_attempts_with_barrier_neighbor_by_reader_state", "d64bec16e6e7070df48b56cdb7afd0390bc4d7680a46d9209c25577055078816"),
    ("cases[1].moves_attempted_total", "9e6296be2bb963df7daa2b230a2a1f34b1bcd655c10fa6c1f6c05782fee95791"),
    ("cases[1].moves_blocked_avoidable_by_reader_state", "f564f9dfe7f01ca41078015fb6c5a59521c1c375ced2d57f49a69254918e46e3"),
    ("cases[1].moves_blocked_barrier_total", "e3d6c4d4599e00882384ca981ee287ed961fa5f3828e2adb5e9ea890ab0d0525"),
    ("cases[1].moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "1a1a5e56973085159434ef0d823b60502cc389af5111995a0ff9e5311e52731a"),
    ("cases[1].moves_blocked_total_by_cause", "f296b7c0d21d0b4984a4b2b9cc4282a63f8bdb7d8e3ae33a6e0c70eeeb924b4f"),
    ("cases[1].mutation_effects", "1f64e79a0b5d5b823333b2a20e3e5e1332e984ad5579324fbbc96776494e4f15"),
    ("cases[1].mutation_outcome_summary", "709633c84b2e324f6106f445db54219e7f5fb86c251fcdc7e2e53c4f2f63a792"),
    ("cases[1].mutation_supply", "e8dcf6faefbbbd8db8d84c204167c07bedf8714f89b9180a57a3ed97f5b2d62f"),
    ("cases[1].mutation_value_totals_by_birth_edge_class", "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"),
    ("cases[1].mutation_value_totals_by_operator", "32ff3c4695c8bc208e6de1b3eb6e552ed091ffb808cf90f4436834ac7f2ee418"),
    ("cases[1].mutational_neighborhood", "8f59256ead86ffda78ec6c0fa41979a22fea7ee86a813be678bc42b20a9fbd7e"),
    ("cases[1].neighborhood_read", "299e8291255cf7ab4fa8aecc66be7173df36b765718841f7de157adbd9a42b65"),
    ("cases[1].predation", "9ecdde608453a8db80d2a45463c02cf31564f7300761ad47972d8b9aa8f56236"),
    ("cases[1].reachable_structure_size_distribution", "e2a193feab36886f386b2e53be369654fc0a7efc0b736b69886e7884d639d386"),
    ("cases[1].reproductive_success_by_cognitive_class", "5dc4f6659caecfa5a558229d0a2141f00adf16e7fe2966938cba9118b36926d9"),
    ("cases[1].ring_rules", "bcf1dce7f9297d4e9ef5d2956cdc115e7292034cd8c6fe439b27d0cd0e6d30bb"),
    ("cases[1].surviving_clade_profiles", "93f668c88d9412c2d05aee07bfc00c83cbe6c4695a62aa61d686a2ca6997e488"),
    ("cases[1].typed_eat_share", "33ac4af3c426fa84e02f7af93d5ba56c214176cb2bfe8c16b14eed4f2b1e5c40"),
    ("cases[1].typed_eats_failed_total", "d0bca111f8628137adc4c16f123496dcdd1d590d06cb5d9acd68b39fe656fb97"),
    ("cases[1].typed_eats_total", "f4acad213519781f06709046ea1f2e3b1e7a24cac605b5abc940ae4586c7b902"),
    ("cases[2].action_attempts", "3392f3b57622873ae7ddcecfbc14c2c04ab0362d939fef7d48b072564006b36c"),
    ("cases[2].avoidable_blocked_share_of_all_moves_by_reader_state", "7f165747c7bf2a56941b4f0183174d12ad0c6edf41d31809802486b1381ae653"),
    ("cases[2].barrier_blocked_fraction_by_reader_state", "a4aadde8545cbc42efbd6783135f5e2f83b682b08173c1ec78356160ca102900"),
    ("cases[2].blocked_move_fraction", "90ffa32aec5a69c737db0175756457510c6b48fd08d00acdccee570cc1b99e26"),
    ("cases[2].carrying", "f446e8ce3cc8dc18283a1d6f418d8e94463d0df58f277990948862d651706c37"),
    ("cases[2].construction", "894a9dec9f2f9750092a1cabf9cbb8fd845e87a8132af9ea3f1e4b95ebec7ff7"),
    ("cases[2].case", "6f8461d8425706f2964d71166c217088766c4d472c544f4e0ac25fa6b56c35ef"),
    ("cases[2].cognition", "2879ed0fb32f7ba0443eaceac8298030d06584bf4f735b7fb25799e988cd26d3"),
    ("cases[2].drift_depth", "d35912a3d48e067be4b556ffe167e8f90a2405e739cd1903b1b0fc06af7ff698"),
    ("cases[2].drives", "af0f41af992c51ec33b385676723219f28a8d12f1a7b31bd427bd8aaf5e4a52f"),
    ("cases[2].energy_flows", "7e7a7d04c420394e277c7b5a86690532b32ec85b56e7e997c6d6737026ea4495"),
    ("cases[2].food_density_total", "0d4cfcc49e0a23824b75ae060778fd179fd83aa76bf8b89a46eedb8e881be853"),
    ("cases[2].gestation", "ee64248c93187379f23ec9eafb6c0a730826139d72ac01e2369c75ee461998ab"),
    ("cases[2].giving", "dc9dfbd44a34a86675c8c6ebb80b4ddd82783838104680df96142b26cce80cea"),
    ("cases[2].grazed_cell_share", "41cf505132f0515cf0d5b727e2badde47d2850eac9b5f4b1edd8cdf88c0f040d"),
    ("cases[2].grazing_modifier_mean", "3e0a96de0cf7231daf61472cb8c3c487d844ff321d84f3ad1976808a0591bfe6"),
    ("cases[2].input_use", "f518512989a1718ed2ee73a0320c9fcbf2be78183ce101e98c33f0c4cf324779"),
    ("cases[2].mesh_dispatches_energy_exhausted_total", "5feceb66ffc86f38d952786c6d696c79c2dbc239dd4e91b46729d73a27fb57e9"),
    ("cases[2].mortality", "2db585d820b6c0245a6c70cfa91c0512d242c96a80c95910b2dff9e0fe196042"),
    ("cases[2].move_attempts_with_barrier_neighbor_by_reader_state", "b80db82691ebc1abfd2bd64e6ccc79baa4b49c53b8d46b93c3957af62903910e"),
    ("cases[2].moves_attempted_total", "b60300641c365f1db9cea77f0c76648ed7c35bbff715d3de360d802d93d8ca7d"),
    ("cases[2].moves_blocked_avoidable_by_reader_state", "ccd3a7d9551ba9e76afc934592978a92d28c72b400bcc332ff7a765b7d4b20fc"),
    ("cases[2].moves_blocked_barrier_total", "4a44dc15364204a80fe80e9039455cc1608281820fe2b24f1e5233ade6af1dd5"),
    ("cases[2].moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "cb221266e9cbb382506581815345a584a1a088549cefef97897afe9ffb545f43"),
    ("cases[2].moves_blocked_total_by_cause", "8474fe60c482f903ab8698fbe4b6c9377f2bb762517bf24bbf7ae99af43fd9cf"),
    ("cases[2].mutation_effects", "b00d8c0fadcfafc3b6b8ec168bf22bc052424410fc59266997ea360a79fd9330"),
    ("cases[2].mutation_outcome_summary", "4dc21abfd04954fa9932914fb18f7f4aeb3b602242c4843aa9b21833f0bd9237"),
    ("cases[2].mutation_supply", "164ff4eeedca6570f997f828f817f04e20f0b34ca2753833513bf94721e80adf"),
    ("cases[2].mutation_value_totals_by_birth_edge_class", "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"),
    ("cases[2].mutation_value_totals_by_operator", "f898dc1fc254e9bb42123aaa7123f7d7a1db57575284c7c49844005c0207f4fb"),
    ("cases[2].mutational_neighborhood", "abdfc500d9e6bd16f822716cbd20f48214e8aecfeaca9be9a92e1ce9e8e62ada"),
    ("cases[2].neighborhood_read", "eae6c9b7f2da1189d9d18f9abaae7742b4d4bb456e0204103ebe7b4862221e0a"),
    ("cases[2].predation", "9ecdde608453a8db80d2a45463c02cf31564f7300761ad47972d8b9aa8f56236"),
    ("cases[2].reachable_structure_size_distribution", "f245e05a7901dec260c42492a90ae9a9b2f8986361e973b5ffc35deb8e69def3"),
    ("cases[2].reproductive_success_by_cognitive_class", "1081bf8519ab0b56eb7795d313b7034ab6359c2938066c3bf2a7c7ce4885b80e"),
    ("cases[2].ring_rules", "68251712dd60a0954a79c20767dd635963f73c01cbd6b37e85a3d1d1a70f931a"),
    ("cases[2].surviving_clade_profiles", "4b5e0c1c8e7be22fbda401e5872f2d43014d601aa8802c9e707879b0ecbf361d"),
    ("cases[2].typed_eat_share", "02a93bda4e2e68b510052110c367661984400806d4bae4426470d0c0ca11ab52"),
    ("cases[2].typed_eats_failed_total", "3d5812abc84c11768aa73a732c85d75dbed439188f5bb3239e9b762ea31d9862"),
    ("cases[2].typed_eats_total", "a25e4a7592dd1f53ab3c84812e9a02b334d84e1dc6467b0b453e9b698f589c20"),
    ("deterministic.graph_work_definition", "1d3f007229b10125cce1e6f6089410696bc4815f557e5dbcbf87fe6a8728f5f1"),
    ("deterministic.per_creature_tick", "5905f42f372fb1b8962fdcae18198d8daa790b0128bfa32370fc0e94d03e8dad"),
    ("deterministic.per_seed", "d525cf847ba0cefbd86ec5e50843b558deb66c50a79e1414852b3bda6e29eb8e"),
    ("deterministic.profile", "f2857331eaaa2e9cccbd83100b31951e0aacc12d9d8fa901017e81db7ec3c34f"),
    ("deterministic.totals", "21b4206d30a0eb0b4619fde963fd3f09bd6ff560461c81b4ddae2c293b8561c1"),
    ("goal_indicators.adaptive_novelty", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.births_per_100_ticks", "07c59f4df3466cb14706ac4b5a59782ae2553ab47bae7a00f7fa2e4b1d67fe0c"),
    ("goal_indicators.drift_depth", "45f46232a4e3bdaa55bc9e054a23c8cbb557da7fc7539203616c24aec11ed67f"),
    ("goal_indicators.evolutionary_activity", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.information_integration", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.learning_dependence", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.lineage_diversity", "8d4e9057f4df1a803997bba9ff7cd556c5bb81439677e3e02b8cbd5e46226c25"),
    ("goal_indicators.memory_dependence", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.memory_sensitivity", "7d770e0eea715221b2fe6b7f7dcece1c725530090d4dcddb475ff478b12e176d"),
    ("goal_indicators.mutational_neighborhood", "45f46232a4e3bdaa55bc9e054a23c8cbb557da7fc7539203616c24aec11ed67f"),
    ("goal_indicators.prediction_dependence", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.reachable_structure_size_distribution", "a0e2b052ccbb5dcb9d6560609c1bd0176bc87cac1b75bf2982a4b449d2967172"),
    ("goal_indicators.reciprocal_interaction", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.strategy_causal_distinctness", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.strategy_count", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.structural_companions", "30a2deb63056ffd11f476f3647086560c9cab3927fac2ea0abf8e6c078a61583"),
    ("goal_indicators.temporal_memory_sensitivity", "b99631373fc74195f64019f21771c217336418dd6ce75a78eaa18e795c42f7af"),
    ("persistence[0]", "1397ac73c3c5cb7a935bc78973fb2bce8fb3e0b1796699d2310130d978cc271f"),
    ("persistence[0].last.births_total", "8527a891e224136950ff32ca212b45bc93f69fbb801c3b1ebedac52775f99e61"),
("persistence[0].last.barrier_cells", "5feceb66ffc86f38d952786c6d696c79c2dbc239dd4e91b46729d73a27fb57e9"),
    ("persistence[0].last.body", "21501c1fb2f413e9a536a032609ca4e30c29185a6161f21113e352377e3554ce"),
    ("persistence[0].last.construction_counts", "301a6aa188c3b280081b5a0974c4c3ae9f53e9a2c2ed7750fcfdafdd1cc1256e"),
    ("persistence[0].last.bundles", "844412f8648efcd145f9fd2b9531b0b25ac2fb77ce807bca302e8ce39f586636"),
    ("persistence[0].last.capacity", "dd0cf555d3d0ca45171b36d556bda056cca5852decc4d283cd707a7060590848"),
    ("persistence[0].last.food_density_total", "52dcb8003ceaf561b1efe20d8e43b1b2d6c64d4b9f6d170338b660d510ad06f5"),
    ("persistence[0].last.grazed_cell_share", "f7d51a4156b2f2ed26a80322b2b65711339ff271320a6120230d1986db8fa999"),
    ("persistence[0].last.grazing_modifier_mean", "2fe22663c8d541b3cd532025a6aeaa35c5775562c7e4edfdfd5259f67a20dd89"),
    ("persistence[0].last.mean_energy", "9b0962630189e2f54cb20355fbd4f43e7e04bb19fef9757deb3119fb251d7a50"),
    ("persistence[0].last.mean_generation", "87db4bae0ee58b37c22af247858caa6f64aeee38669db4dc52d71f5f4e6bb488"),
    ("persistence[0].last.mean_genome_size", "45d48d5e3ad53f3846ec77b3729dd1f31d24b0d22330a8a2872f2b0a0cb77736"),
    ("persistence[0].last.mean_mesh_nodes", "3095975de6eac5487714592e709453fd0492f097a285fbe906006e0a4e4f708c"),
    ("persistence[0].last.mean_wired_sinks", "a56e2831a50142832e94cac312c7b02e06cd6acc234f7324adda24f4e476b491"),
    ("persistence[0].last.move_attempts_with_barrier_neighbor_by_reader_state", "08ff183bb6c41c4cc56ea9399ae9bd537ffa5a39cdd71f6b4055977f1fb73820"),
    ("persistence[0].last.moves_attempted_total", "94ad0b5b0a595b7eaafe9404423d8543b4c8dcfc26ecffb44f6894e2ca46fd61"),
    ("persistence[0].last.moves_blocked_avoidable_by_reader_state", "dea232d64032b1cd655a2c147f2a9765d7b3cfcfbda0ee4808005121a6cfb676"),
    ("persistence[0].last.moves_blocked_barrier_total", "5feceb66ffc86f38d952786c6d696c79c2dbc239dd4e91b46729d73a27fb57e9"),
    ("persistence[0].last.moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "08ff183bb6c41c4cc56ea9399ae9bd537ffa5a39cdd71f6b4055977f1fb73820"),
    ("persistence[0].last.moves_blocked_total_by_cause", "8cbe303366b8de37c3e61ad2f98fedcf77f1a099a90f100037b0124da8e7feef"),
    ("persistence[0].last.occupancy_grid", "646680153c14087e3260efee68c5dc25791cb0bb8897c5d5c3eba6ebab444667"),
    ("persistence[0].last.plasticity_census", "b02904967d740f611cce296d7a34a3d44c407b1f3e545fd79594858b3f393df2"),
    ("persistence[0].last.population", "c6f3ac57944a531490cd39902d0f777715fd005efac9a30622d5f5205e7f6894"),
    ("persistence[0].last.sensor_census", "190c767ec97956d29f8c893f1c8773c041f3f16204f477988925f78881134699"),
    ("persistence[0].last.shannon_entropy_nats", "96fc46340a7240f2ececc02066dcf7e8251578f013e08dca69e643f4c7cc9fb2"),
    ("persistence[0].last.shares", "bd5c3a75962dea5e613d88f24b33126d86fd0573dacbb93f27fb9c89c00e3d85"),
    ("persistence[0].last.surviving_founder_clade_count", "c2356069e9d1e79ca924378153cfbbfb4d4416b1f99d41a2940bfdb66c5319db"),
    ("persistence[0].last.tick", "811786ad1ae74adfdd20dd0372abaaebc6246e343aebd01da0bfc4c02bf0106c"),
    ("persistence[0].last.typed_eats_total", "14ecec56fe5216e14c61e0be2519ff5d38009bdadb132f759f5dad3599833cb4"),
    ("persistence[0].samples", "16319c4e0bc397c6a08aecc2208f42a3308bc26b36f54dd6947ceb74490be429"),
    ("persistence[1]", "94dba1ad337cb693b91905446f6605ee360133fe9504552ff21e40efe48bfb73"),
    ("persistence[1].last.births_total", "eb1e33e8a81b697b75855af6bfcdbcbf7cbbde9f94962ceaec1ed8af21f5a50f"),
("persistence[1].last.barrier_cells", "07bed92aab16ecdd9c886a79e44f0c0b02d70c746c593eaa3b8acf24e687bcd8"),
    ("persistence[1].last.body", "e32242814369006387fad5203e04b213a55d3805d72a5479416b9d191ff5bc36"),
    ("persistence[1].last.construction_counts", "301a6aa188c3b280081b5a0974c4c3ae9f53e9a2c2ed7750fcfdafdd1cc1256e"),
    ("persistence[1].last.bundles", "bdb853b9e3389b4fe52c22c21c9092eadf56ae0e79948d95d312c4aef64707e5"),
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
    ("persistence[1].last.sensor_census", "a55ca89ec078a5ad3da11ffce280c8f6db727490e0c53b0e0f054d917503cd56"),
    ("persistence[1].last.shannon_entropy_nats", "5bb6fd53d90756f0ffdb702cf9e1248e0571361fec9ca1a6c1f28fa6dc80062e"),
    ("persistence[1].last.shares", "ae802d397c5745f359ab081e405632673d416a7fcb5540700a59037e762feb15"),
    ("persistence[1].last.surviving_founder_clade_count", "f5ca38f748a1d6eaf726b8a42fb575c3c71f1864a8143301782de13da2d9202b"),
    ("persistence[1].last.tick", "811786ad1ae74adfdd20dd0372abaaebc6246e343aebd01da0bfc4c02bf0106c"),
    ("persistence[1].last.typed_eats_total", "f4acad213519781f06709046ea1f2e3b1e7a24cac605b5abc940ae4586c7b902"),
    ("persistence[1].samples", "301be7789d8c3cea525c07cc7e918c2b0c7cd36e7bf9c03cfede9469b3d4ebe9"),
    ("persistence[2]", "d2658526b2722a4b59a87af189ee64c314c849c9d0f977d8a8c8bdb433e68df5"),
    ("persistence[2].last.births_total", "44cb730c420480a0477b505ae68af508fb90f96cf0ec54c6ad16949dd427f13a"),
("persistence[2].last.barrier_cells", "7f2253d7e228b22a08bda1f09c516f6fead81df6536eb02fa991a34bb38d9be8"),
    ("persistence[2].last.body", "0d368a81b4a5997f05a46b1818c80260a34d4ce2cb1c0216de02664daf8b69ff"),
    ("persistence[2].last.construction_counts", "301a6aa188c3b280081b5a0974c4c3ae9f53e9a2c2ed7750fcfdafdd1cc1256e"),
    ("persistence[2].last.bundles", "673752dd96ae70f7b7c1fdec3307de0d8fbff901000efc617e11732fa19d8f5a"),
    ("persistence[2].last.capacity", "162d92b0b85d709ea844638b501cc8a3dcc7aacbee9ec76d62dfac4132a9b87b"),
    ("persistence[2].last.food_density_total", "0d4cfcc49e0a23824b75ae060778fd179fd83aa76bf8b89a46eedb8e881be853"),
    ("persistence[2].last.grazed_cell_share", "41cf505132f0515cf0d5b727e2badde47d2850eac9b5f4b1edd8cdf88c0f040d"),
    ("persistence[2].last.grazing_modifier_mean", "3e0a96de0cf7231daf61472cb8c3c487d844ff321d84f3ad1976808a0591bfe6"),
    ("persistence[2].last.mean_energy", "6a689a5e144cbc5c84aa0dbb7a0ceb7699a943abca98039ead2e5180ba15699e"),
    ("persistence[2].last.mean_generation", "2f444b64abd4ee243acafd863480a20c555e98253925fcd49d0e8a3c1415e1ef"),
    ("persistence[2].last.mean_genome_size", "ef846df6dd14118e49b7ac217a088617b92849cbd0504a837377eb998f285dfa"),
    ("persistence[2].last.mean_mesh_nodes", "45b767271c7afe402b235e5cfd8f7dc90c72d63de25ff4d34d59aa1597bf7843"),
    ("persistence[2].last.mean_wired_sinks", "a140561d3e435ea6331054c16f5f7473b845aeba771310fee4a63239ffeeb845"),
    ("persistence[2].last.move_attempts_with_barrier_neighbor_by_reader_state", "b80db82691ebc1abfd2bd64e6ccc79baa4b49c53b8d46b93c3957af62903910e"),
    ("persistence[2].last.moves_attempted_total", "b60300641c365f1db9cea77f0c76648ed7c35bbff715d3de360d802d93d8ca7d"),
    ("persistence[2].last.moves_blocked_avoidable_by_reader_state", "ccd3a7d9551ba9e76afc934592978a92d28c72b400bcc332ff7a765b7d4b20fc"),
    ("persistence[2].last.moves_blocked_barrier_total", "4a44dc15364204a80fe80e9039455cc1608281820fe2b24f1e5233ade6af1dd5"),
    ("persistence[2].last.moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "cb221266e9cbb382506581815345a584a1a088549cefef97897afe9ffb545f43"),
    ("persistence[2].last.moves_blocked_total_by_cause", "8474fe60c482f903ab8698fbe4b6c9377f2bb762517bf24bbf7ae99af43fd9cf"),
    ("persistence[2].last.occupancy_grid", "fc0183fb4440d5152b1f0f48177bc3dfbda1c7dc5e54ebc400e0f5a7fb9a234e"),
    ("persistence[2].last.plasticity_census", "8826ca8efdbb68a653502c1f822c6892569d1df9324a3c4796dc8bfda44381cc"),
    ("persistence[2].last.population", "25fc0e7096fc653718202dc30b0c580b8ab87eac11a700cba03a7c021bc35b0c"),
    ("persistence[2].last.sensor_census", "735df95182ae1647df88e9455853c041dbf9de577178faa9f6c8b11e9f2332dc"),
    ("persistence[2].last.shannon_entropy_nats", "eaf2b4b4f3e748007b6cd59228e5e7250d5c650c9e5e8e53ea3b5e294527d71f"),
    ("persistence[2].last.shares", "ffc2ede3754436987d1c6eb3f3de760b3b052db2b4d40c92778828387943e041"),
    ("persistence[2].last.surviving_founder_clade_count", "785f3ec7eb32f30b90cd0fcf3657d388b5ff4297f2f9716ff66e9b69c05ddd09"),
    ("persistence[2].last.tick", "811786ad1ae74adfdd20dd0372abaaebc6246e343aebd01da0bfc4c02bf0106c"),
    ("persistence[2].last.typed_eats_total", "a25e4a7592dd1f53ab3c84812e9a02b334d84e1dc6467b0b453e9b698f589c20"),
    ("persistence[2].samples", "7571af6c8554bfff0b161a7f4c01e26470635976ef1bc9be3f114cc438b075b9"),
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
    ("evolved_neighborhood", "70ba53b5730e8ab1d570693a6a3888618b136903c2ca7c3d335945ad62e10b21"),
    ("generation_distribution", "78759ebefd64bbe86da1a6b58e7a8b33839485ef7abbce24ad6b921e13ecb53b"),
    ("gestation", "5b3476658aae17b52c06058aafecc99b1a800b609d634211ab067762fa6fe523"),
    ("lineage_diversity", "87f75640c8fa7b1e176769020468016568dd14c5aaddd1c13a57584e60d0bbae"),
    ("memory_sensitivity", "eca8c579acc0cae4a9830ad20d9bb232e13d0d2528b8994799ce51499563544d"),
    ("neighborhood_read", "2ecd6dbe789e4c1114f337b9e74f5b6fe82d33e3b8b74319b9fbcd6afa27984e"),
    ("read_exposure", "4cbee6c66999823ccd216ddbb8ad295d5bc046066743d0ae02890ed8d42657f3"),
    ("sample", "c625a15ac4d07f094a8e878feb6d9a24f508393271c8f04425b4d72f48df9a60"),
    ("selected_cohort", "89274df5dcfedc05819b2df629c6397473f183b06d06ffad5ecc1bee9d04fc0b"),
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
    ("sample", "5d948adecd2cbd36488a21ab8bcb3ba19037979d49089d13c00f3f89de3357f0"),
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
    ("all", "8b81054411d64c5564a17b7db560cf0a261c0f0b4f946b63ea181fb91098775d"),
    ("graph_unreachable", "cf8c81210e4b9e3e4716b5bea7e2c15074d763d54609946b8d60db7a74367b19"),
    ("none", "cf8c81210e4b9e3e4716b5bea7e2c15074d763d54609946b8d60db7a74367b19"),
];
