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
//! `REPORT_PINS` `cases[i].carrying` pins.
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
    ("cases[0].carrying", "6016223471fd67d689888e90e8fc33493e68d6f7a4402bfa364746d86ae1bd88"),
    ("cases[0].case", "85e091e8870396ec71fbe4614f35442cb0a2e4bd29bc4aafbfaefdfad07a635e"),
    ("cases[0].cognition", "001bf00054de3ea247101f3658f0b23c1b6440bee77109cc32fd5c83c06947b0"),
    ("cases[0].drift_depth", "d35912a3d48e067be4b556ffe167e8f90a2405e739cd1903b1b0fc06af7ff698"),
    ("cases[0].drives", "4bcf68caf106f202d8ce822143d83f8bec48fa1df9f07bb5ff616a9385d2ad35"),
    ("cases[0].energy_flows", "6f75ba5c6be49b230d78537a7a6b28ba079589787a7fb51583559176ce216843"),
    ("cases[0].food_density_total", "52dcb8003ceaf561b1efe20d8e43b1b2d6c64d4b9f6d170338b660d510ad06f5"),
    ("cases[0].gestation", "07dcbd0e4ce59f0269f62d41d7d948f74b9cbc6eeac381600bcaef076f320af3"),
    ("cases[0].giving", "dc9dfbd44a34a86675c8c6ebb80b4ddd82783838104680df96142b26cce80cea"),
    ("cases[0].grazed_cell_share", "f7d51a4156b2f2ed26a80322b2b65711339ff271320a6120230d1986db8fa999"),
    ("cases[0].grazing_modifier_mean", "2fe22663c8d541b3cd532025a6aeaa35c5775562c7e4edfdfd5259f67a20dd89"),
    ("cases[0].input_use", "a45093584a34f8be581ea138863153993e2cd0dee9ceac0d96f8758aceb1ee27"),
    ("cases[0].mesh_dispatches_energy_exhausted_total", "5feceb66ffc86f38d952786c6d696c79c2dbc239dd4e91b46729d73a27fb57e9"),
    ("cases[0].mortality", "0e4be2712fe58a8ced29201175507ccdbef15c738dd9366b6c7cb1892540b06a"),
    ("cases[0].move_attempts_with_barrier_neighbor_by_reader_state", "08ff183bb6c41c4cc56ea9399ae9bd537ffa5a39cdd71f6b4055977f1fb73820"),
    ("cases[0].moves_attempted_total", "94ad0b5b0a595b7eaafe9404423d8543b4c8dcfc26ecffb44f6894e2ca46fd61"),
    ("cases[0].moves_blocked_avoidable_by_reader_state", "dea232d64032b1cd655a2c147f2a9765d7b3cfcfbda0ee4808005121a6cfb676"),
    ("cases[0].moves_blocked_barrier_total", "5feceb66ffc86f38d952786c6d696c79c2dbc239dd4e91b46729d73a27fb57e9"),
    ("cases[0].moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "08ff183bb6c41c4cc56ea9399ae9bd537ffa5a39cdd71f6b4055977f1fb73820"),
    ("cases[0].moves_blocked_total_by_cause", "8cbe303366b8de37c3e61ad2f98fedcf77f1a099a90f100037b0124da8e7feef"),
    ("cases[0].mutation_effects", "013061502590f2b79511dba01b714f99abea5c92f2ef84a03283d22adee07f80"),
    ("cases[0].mutation_outcome_summary", "0c4c394a3158c77dcfd8c6bd06c77755b6f42915a90f4d06f27218b734d07cb1"),
    ("cases[0].mutation_supply", "65192f30917bde3761e7b14dc9c4441c2c63b0af228dafb049213cc05daf78b5"),
    ("cases[0].mutation_value_totals_by_birth_edge_class", "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"),
    ("cases[0].mutation_value_totals_by_operator", "686bc54a2089b68ca2a3077943d38585a5ae6dfcbb67313dc13638005d6692c4"),
    ("cases[0].mutational_neighborhood", "47d087ad22c1d75e60f6a67c7dec1942cba20f82ff456662dba001904390b7b4"),
    ("cases[0].neighborhood_read", "469d2c86164badee1e4d92f3225a1af281a6ff4c5ec4bc67bd00d0630e1ac292"),
    ("cases[0].predation", "9ecdde608453a8db80d2a45463c02cf31564f7300761ad47972d8b9aa8f56236"),
    ("cases[0].reachable_structure_size_distribution", "5611eb332e12d8308b42a151cfb15a562128761e731286f5b9be4d525aee7e84"),
    ("cases[0].reproductive_success_by_cognitive_class", "eccae5133cd3f4fca078eef42e8038f7113e4c455f8fd81dc6dc56137a7974f8"),
    ("cases[0].ring_rules", "6f2274c3c5e556b54596ab52d0466c188c1d28bec10cacf7378ececc3fe19f4c"),
    ("cases[0].surviving_clade_profiles", "c61c7385b5e39d70fa7aebef55b088c2e04ee3cf75378aa98f3b965ac8461693"),
    ("cases[0].typed_eat_share", "02a93bda4e2e68b510052110c367661984400806d4bae4426470d0c0ca11ab52"),
    ("cases[0].typed_eats_failed_total", "3d5812abc84c11768aa73a732c85d75dbed439188f5bb3239e9b762ea31d9862"),
    ("cases[0].typed_eats_total", "14ecec56fe5216e14c61e0be2519ff5d38009bdadb132f759f5dad3599833cb4"),
    ("cases[1].action_attempts", "9ef9f0fb9b29d595c7f362e2e68af51c1e00adbda44ee667db3ea27fd33a94c5"),
    ("cases[1].avoidable_blocked_share_of_all_moves_by_reader_state", "d8deb39e444aa8ab70434d8df14b17296b749ed9ca50e491bfd28456f938bd20"),
    ("cases[1].barrier_blocked_fraction_by_reader_state", "635df90870e95ecccc5ab5bd022261f0b5bacb563403f35e9ba376f5a96c07a6"),
    ("cases[1].blocked_move_fraction", "f67c8ec063b34970852d2982199e32f92a36d92cfaf029bed1e0dd93863c8ae2"),
    ("cases[1].carrying", "7e07a675544febc7e0d7b861a60f67ca5c42d4e09306a476e66413acd14ece6e"),
    ("cases[1].case", "cd7e25c5b928741b02eb4f7f9ea6116cfb1a1d4edf259fd103349390cc6c5f36"),
    ("cases[1].cognition", "2279eca8f8feb9c30ff93ba829382392a9551540f35765fcb1b12f6a66a6cd9e"),
    ("cases[1].drift_depth", "feef28e33963dc58ac31cb082be3551129f730d0f96943b1b22b61691dfa6591"),
    ("cases[1].drives", "f1cdbeb8e66e0b57a2d2dbbb4435996e9b068dad70dea94b1dd3c41416f9ff72"),
    ("cases[1].energy_flows", "955cdf56c29255b31f3de7ee16380b201929e9d91f9ff4d911ce4b38060b54e6"),
    ("cases[1].food_density_total", "afed99176392b58fd763d61deed49f6b0edfea1148e1584502e19625d2d44ebb"),
    ("cases[1].gestation", "513197df868dd1064e31862bd8ac4809f024f67ff27d3a04e9ffcc4522151439"),
    ("cases[1].giving", "dc9dfbd44a34a86675c8c6ebb80b4ddd82783838104680df96142b26cce80cea"),
    ("cases[1].grazed_cell_share", "2f8c655f5d6f54e363e3770912cfce655606ca85e8b0da5d56adc50f243105f4"),
    ("cases[1].grazing_modifier_mean", "a155fcd990f15f5062d53db5d2cef48eacb8b1a92bdd53daa4aceda44d0663c0"),
    ("cases[1].input_use", "f731717f136536961485b03994982f834a8302ca74727d0bbee4d7cf73253176"),
    ("cases[1].mesh_dispatches_energy_exhausted_total", "5feceb66ffc86f38d952786c6d696c79c2dbc239dd4e91b46729d73a27fb57e9"),
    ("cases[1].mortality", "6c8c4f17a3185eb356f49c58b6db684db4d57be4303f7e68807dd21619f58fc1"),
    ("cases[1].move_attempts_with_barrier_neighbor_by_reader_state", "191d0968bb58744a9cec80677775a15322b928b89573e0a5e6da1c4017f39d33"),
    ("cases[1].moves_attempted_total", "396b8e65a84afe48d62b470e74299638c2d9144bafba47b6027bf1b388010dbd"),
    ("cases[1].moves_blocked_avoidable_by_reader_state", "fe44ad35f22df37a5f3ce45288068f1378c9efe8079f5295815243956f89ce2f"),
    ("cases[1].moves_blocked_barrier_total", "bbb965ab0c80d6538cf2184babad2a564a010376712012bd07b0af92dcd3097d"),
    ("cases[1].moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "a07ee681d7219141e93a71136033dc2b22be5cf993f2f617e8da1a3b9f6617dd"),
    ("cases[1].moves_blocked_total_by_cause", "41fb3e429d021560ae42380b32eaa614ddbc517d95b537f8173d232d616b30d6"),
    ("cases[1].mutation_effects", "04d85f45789d5a7e3f55c60c0d3619b305dd2fab6e1ff5fa824547cd8650b549"),
    ("cases[1].mutation_outcome_summary", "9bf26e234970d1ce4e7aa477c43b0d33c3c7aecaf141630fce18ebe8222c8dc5"),
    ("cases[1].mutation_supply", "cc2805a3fc53ba28d834d4e466cd58f4b74661f19256e2a53f58306b501ea919"),
    ("cases[1].mutation_value_totals_by_birth_edge_class", "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"),
    ("cases[1].mutation_value_totals_by_operator", "44120745eca25aab8d304a05b94af5305d7e33291c3ff9675bbe102e892fdca2"),
    ("cases[1].mutational_neighborhood", "ba1477cc3798a971786624a6c80c29669c0dc749a0f8f37580b178f9908f1d09"),
    ("cases[1].neighborhood_read", "03e5e9d7449969a46f918efed6a5242c1cbb6b8b64302c0ff94fa5450de3168d"),
    ("cases[1].predation", "9ecdde608453a8db80d2a45463c02cf31564f7300761ad47972d8b9aa8f56236"),
    ("cases[1].reachable_structure_size_distribution", "7c099560394d0af11dc34f687aab1efae6b65290956ea45dc4fc7d55f284bef7"),
    ("cases[1].reproductive_success_by_cognitive_class", "98d82158087d86b0cd345ef7ff6e855cb9903cc3e4902ba36f449e0a17e4986d"),
    ("cases[1].ring_rules", "491c4c78ed594754f4521a1839ab7c56f07b050a1ce5e57e8cd16b12e9b2a0d8"),
    ("cases[1].surviving_clade_profiles", "1d3e6e5f0f5d40226aafcb446a8b73b0ac4df3895812bba71f7bb619a7a54dda"),
    ("cases[1].typed_eat_share", "33ac4af3c426fa84e02f7af93d5ba56c214176cb2bfe8c16b14eed4f2b1e5c40"),
    ("cases[1].typed_eats_failed_total", "d0bca111f8628137adc4c16f123496dcdd1d590d06cb5d9acd68b39fe656fb97"),
    ("cases[1].typed_eats_total", "a30a989e62a6a402575417ea1c9f7b0f34a33592b577bb36a12b7033d6acfc87"),
    ("cases[2].action_attempts", "8d4735be2ccb07f01e37fb89dc78c889e2c94307a0456813c32f8c8fcb2406d1"),
    ("cases[2].avoidable_blocked_share_of_all_moves_by_reader_state", "00d20aac7b3eb4e3503bfe053123fdccf722fbc8218903e1b1df8aefe1219b4e"),
    ("cases[2].barrier_blocked_fraction_by_reader_state", "a4aadde8545cbc42efbd6783135f5e2f83b682b08173c1ec78356160ca102900"),
    ("cases[2].blocked_move_fraction", "d71fd1b54f9e3f0c341d2dc2b68392d871278f29f07e9ace25909ba27a55348d"),
    ("cases[2].carrying", "6016223471fd67d689888e90e8fc33493e68d6f7a4402bfa364746d86ae1bd88"),
    ("cases[2].case", "6f8461d8425706f2964d71166c217088766c4d472c544f4e0ac25fa6b56c35ef"),
    ("cases[2].cognition", "99ac2b978c6799b80ae3aacf35a933244506aeda8d1bed2d8d8dc4ef680019c1"),
    ("cases[2].drift_depth", "d35912a3d48e067be4b556ffe167e8f90a2405e739cd1903b1b0fc06af7ff698"),
    ("cases[2].drives", "af0f41af992c51ec33b385676723219f28a8d12f1a7b31bd427bd8aaf5e4a52f"),
    ("cases[2].energy_flows", "741f69998c8fd2e0a42ddd27b4c27b00fde157418d87bdf8bfddf166d8f1eb9d"),
    ("cases[2].food_density_total", "e1879681334e7e92a3ffdf4701c0256284cd20b53289bf84b3247f3ca57aad40"),
    ("cases[2].gestation", "ee64248c93187379f23ec9eafb6c0a730826139d72ac01e2369c75ee461998ab"),
    ("cases[2].giving", "dc9dfbd44a34a86675c8c6ebb80b4ddd82783838104680df96142b26cce80cea"),
    ("cases[2].grazed_cell_share", "212dd102e34247ddd4e7ac2b5d299d3ea206149942508adcc9a3d55a1a18f6fb"),
    ("cases[2].grazing_modifier_mean", "391fd3f9b6ed0e8e757f0c19a83532104110867b51599f99fd68f414ef42bac7"),
    ("cases[2].input_use", "0202db242e2047d6cc56ee8c636adcd7994d2769d0937cd650b1b9334da2f530"),
    ("cases[2].mesh_dispatches_energy_exhausted_total", "5feceb66ffc86f38d952786c6d696c79c2dbc239dd4e91b46729d73a27fb57e9"),
    ("cases[2].mortality", "2db585d820b6c0245a6c70cfa91c0512d242c96a80c95910b2dff9e0fe196042"),
    ("cases[2].move_attempts_with_barrier_neighbor_by_reader_state", "b80db82691ebc1abfd2bd64e6ccc79baa4b49c53b8d46b93c3957af62903910e"),
    ("cases[2].moves_attempted_total", "09dc1bb2b25a72c6a5deecbd211750ba6f81b0bd809a2475eefcad2c11ab9091"),
    ("cases[2].moves_blocked_avoidable_by_reader_state", "bacef8a673cdcce235ce39a4c8c18eac90a1795f146b3b39b120a65477677b7d"),
    ("cases[2].moves_blocked_barrier_total", "4a44dc15364204a80fe80e9039455cc1608281820fe2b24f1e5233ade6af1dd5"),
    ("cases[2].moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "cb221266e9cbb382506581815345a584a1a088549cefef97897afe9ffb545f43"),
    ("cases[2].moves_blocked_total_by_cause", "fb1879d75a8fb64420c1f41660fc220b831851573d2a0e19b138cede060b8aa3"),
    ("cases[2].mutation_effects", "ab8535f10368ff9175c8d1a4cec434a8260ff59f2a58f50843e7de0df9b2f1b0"),
    ("cases[2].mutation_outcome_summary", "4dc21abfd04954fa9932914fb18f7f4aeb3b602242c4843aa9b21833f0bd9237"),
    ("cases[2].mutation_supply", "0cb014a0d819619df20342a489ae3a818d90135c057381074948bd837bb3779c"),
    ("cases[2].mutation_value_totals_by_birth_edge_class", "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"),
    ("cases[2].mutation_value_totals_by_operator", "f898dc1fc254e9bb42123aaa7123f7d7a1db57575284c7c49844005c0207f4fb"),
    ("cases[2].mutational_neighborhood", "75b297b6e34b7ec1a88140c58115db596e40e80bc99bd28c267dbb90b66b2bf0"),
    ("cases[2].neighborhood_read", "eae6c9b7f2da1189d9d18f9abaae7742b4d4bb456e0204103ebe7b4862221e0a"),
    ("cases[2].predation", "9ecdde608453a8db80d2a45463c02cf31564f7300761ad47972d8b9aa8f56236"),
    ("cases[2].reachable_structure_size_distribution", "78352007ac0aaadcd324e89036fec20aef263a58bfb2a1929209b40f0202bc35"),
    ("cases[2].reproductive_success_by_cognitive_class", "1081bf8519ab0b56eb7795d313b7034ab6359c2938066c3bf2a7c7ce4885b80e"),
    ("cases[2].ring_rules", "68251712dd60a0954a79c20767dd635963f73c01cbd6b37e85a3d1d1a70f931a"),
    ("cases[2].surviving_clade_profiles", "1eabe407e4d9bb2011863d079435ae3b6d6f88a56ba43411581d5a471977ef0d"),
    ("cases[2].typed_eat_share", "02a93bda4e2e68b510052110c367661984400806d4bae4426470d0c0ca11ab52"),
    ("cases[2].typed_eats_failed_total", "3d5812abc84c11768aa73a732c85d75dbed439188f5bb3239e9b762ea31d9862"),
    ("cases[2].typed_eats_total", "69676a6803c0de740cee449528abf60c631482d2634af0ad2521b61df7ecfda5"),
    ("deterministic.graph_work_definition", "1d3f007229b10125cce1e6f6089410696bc4815f557e5dbcbf87fe6a8728f5f1"),
    ("deterministic.per_creature_tick", "8f05b10c6c42a5306a155e9b586d05f2824015bdf2041632106cd766c9aa6393"),
    ("deterministic.per_seed", "246d1ca2e6d69960624d720f3c207cb50f57a3eb3bef93dcf6ebd3e79a656928"),
    ("deterministic.profile", "f2857331eaaa2e9cccbd83100b31951e0aacc12d9d8fa901017e81db7ec3c34f"),
    ("deterministic.totals", "11034436ca561869452e973cd38841d46e5dba8e2757ce5d0accfce9bbf319ac"),
    ("goal_indicators.adaptive_novelty", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.births_per_100_ticks", "445b514a6a64bf734ccbb896eb9a5d45610c0e8830c457bd5390b53d2c314831"),
    ("goal_indicators.drift_depth", "45f46232a4e3bdaa55bc9e054a23c8cbb557da7fc7539203616c24aec11ed67f"),
    ("goal_indicators.evolutionary_activity", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.information_integration", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.learning_dependence", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.lineage_diversity", "fae3fa57ee2d1d9e904aeceb11b48fdb11eb7ccd8bd1f131fce03a2c6db16a80"),
    ("goal_indicators.memory_dependence", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.memory_sensitivity", "f4519eb6993459c4240dd2d1cc83ed1d3cca7b21951c5eea41d0b0825d9d9dbb"),
    ("goal_indicators.mutational_neighborhood", "45f46232a4e3bdaa55bc9e054a23c8cbb557da7fc7539203616c24aec11ed67f"),
    ("goal_indicators.prediction_dependence", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.reachable_structure_size_distribution", "a57af5aee0b5b8ec84dd3a67a78d2ef8b4eeb40a252791f97047ab2ec2ed1525"),
    ("goal_indicators.reciprocal_interaction", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.strategy_causal_distinctness", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.strategy_count", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.structural_companions", "053ba47ebf2a42dc5ef10a1e0ac3c8a01ee0dde3bf90bc276a7688548ae0488c"),
    ("goal_indicators.temporal_memory_sensitivity", "e9196b0fe73b74a370ccfa48516ca171cbf0adeeabae44bb629f5395eb7cafd8"),
    ("persistence[0]", "0521e1ca5a4d28b858faa56ea21c73bcd9e372790d2bf244bb7d51ffe2f12e98"),
    ("persistence[0].last.births_total", "8527a891e224136950ff32ca212b45bc93f69fbb801c3b1ebedac52775f99e61"),
    ("persistence[0].last.body", "23e32be2793156d8a949a2f169f9f9b48c4858f1b4ad5d89184d0ceee10db9ce"),
    ("persistence[0].last.bundles", "207bc7dd14224ea29336f67b0a3a1593d314d0715625d6c3ca3bab0b5184397b"),
    ("persistence[0].last.capacity", "737edc51a557e7583e8c2b5ab6717adb6b8f172fff9287259b41e2c4fb66610a"),
    ("persistence[0].last.food_density_total", "52dcb8003ceaf561b1efe20d8e43b1b2d6c64d4b9f6d170338b660d510ad06f5"),
    ("persistence[0].last.grazed_cell_share", "f7d51a4156b2f2ed26a80322b2b65711339ff271320a6120230d1986db8fa999"),
    ("persistence[0].last.grazing_modifier_mean", "2fe22663c8d541b3cd532025a6aeaa35c5775562c7e4edfdfd5259f67a20dd89"),
    ("persistence[0].last.mean_energy", "4d45519667b013eb93cc31bb0896a70aa3a676ffb1623f8bb4ca8d3e854d66c3"),
    ("persistence[0].last.mean_generation", "87db4bae0ee58b37c22af247858caa6f64aeee38669db4dc52d71f5f4e6bb488"),
    ("persistence[0].last.mean_genome_size", "6bf250be3d4285e1dcd2ab9e1d186318df79ab8f974107d88204c244984d490d"),
    ("persistence[0].last.mean_mesh_nodes", "3095975de6eac5487714592e709453fd0492f097a285fbe906006e0a4e4f708c"),
    ("persistence[0].last.mean_wired_sinks", "6ee5523395483e1d2aa0b7b101e7cf442716b6570525eb2caf56c764617766b4"),
    ("persistence[0].last.move_attempts_with_barrier_neighbor_by_reader_state", "08ff183bb6c41c4cc56ea9399ae9bd537ffa5a39cdd71f6b4055977f1fb73820"),
    ("persistence[0].last.moves_attempted_total", "94ad0b5b0a595b7eaafe9404423d8543b4c8dcfc26ecffb44f6894e2ca46fd61"),
    ("persistence[0].last.moves_blocked_avoidable_by_reader_state", "dea232d64032b1cd655a2c147f2a9765d7b3cfcfbda0ee4808005121a6cfb676"),
    ("persistence[0].last.moves_blocked_barrier_total", "5feceb66ffc86f38d952786c6d696c79c2dbc239dd4e91b46729d73a27fb57e9"),
    ("persistence[0].last.moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "08ff183bb6c41c4cc56ea9399ae9bd537ffa5a39cdd71f6b4055977f1fb73820"),
    ("persistence[0].last.moves_blocked_total_by_cause", "8cbe303366b8de37c3e61ad2f98fedcf77f1a099a90f100037b0124da8e7feef"),
    ("persistence[0].last.occupancy_grid", "646680153c14087e3260efee68c5dc25791cb0bb8897c5d5c3eba6ebab444667"),
    ("persistence[0].last.plasticity_census", "1aa95fd7cebc1926db5f7940944d0753eeb3a880031e29ce73adc0914a1b5f9f"),
    ("persistence[0].last.population", "c6f3ac57944a531490cd39902d0f777715fd005efac9a30622d5f5205e7f6894"),
    ("persistence[0].last.sensor_census", "4ddb1360e40d335ab701605c33b6d2789f9ee06bd93f219487d220e1fe942376"),
    ("persistence[0].last.shannon_entropy_nats", "96fc46340a7240f2ececc02066dcf7e8251578f013e08dca69e643f4c7cc9fb2"),
    ("persistence[0].last.shares", "b338fd897cca044a861640a2ee0009b9edb356793a5292e5e21d69c22526065d"),
    ("persistence[0].last.surviving_founder_clade_count", "c2356069e9d1e79ca924378153cfbbfb4d4416b1f99d41a2940bfdb66c5319db"),
    ("persistence[0].last.tick", "811786ad1ae74adfdd20dd0372abaaebc6246e343aebd01da0bfc4c02bf0106c"),
    ("persistence[0].last.typed_eats_total", "14ecec56fe5216e14c61e0be2519ff5d38009bdadb132f759f5dad3599833cb4"),
    ("persistence[0].samples", "f7e129f3d3e8e6645014d993be8b0bc4a7ff5ddf98ce9df0f9f30f9257d14331"),
    ("persistence[1]", "3eb378ecfb20bfe9375d2afc412470420303d7c1db18d58aca0bd8ee213e825d"),
    ("persistence[1].last.births_total", "e29c9c180c6279b0b02abd6a1801c7c04082cf486ec027aa13515e4f3884bb6b"),
    ("persistence[1].last.body", "2d0d163540d876554c420a66111b4ac8fd5adbbbfafc8c0d8c464907a7a71abf"),
    ("persistence[1].last.bundles", "13afcf6ece285b0a4dc87c45b61c355af8c8b4e508bd5b6061804224f10fc504"),
    ("persistence[1].last.capacity", "e18b50498770ab8544e43b7331ffdce8ef4b55bde9bf11ddd101cf67304cd500"),
    ("persistence[1].last.food_density_total", "afed99176392b58fd763d61deed49f6b0edfea1148e1584502e19625d2d44ebb"),
    ("persistence[1].last.grazed_cell_share", "2f8c655f5d6f54e363e3770912cfce655606ca85e8b0da5d56adc50f243105f4"),
    ("persistence[1].last.grazing_modifier_mean", "a155fcd990f15f5062d53db5d2cef48eacb8b1a92bdd53daa4aceda44d0663c0"),
    ("persistence[1].last.mean_energy", "c09b4e9a851ba6e7ab529c34b368f90af3a57e4c27049c9a7617c6435216b0d9"),
    ("persistence[1].last.mean_generation", "983ac4238ef67a7ef78ac6b1a0390577140081349a85b7b7519fa55fe267e43e"),
    ("persistence[1].last.mean_genome_size", "b1e55771001d2f3eeeac8759bae65677a165e99952d49bfb6b9a6c398cf2106c"),
    ("persistence[1].last.mean_mesh_nodes", "af4ba44d4a5e9c2bc52afe9978a090e350f7819b1c2b1d785169b6a25e9b8160"),
    ("persistence[1].last.mean_wired_sinks", "e631b321d68474a4aa05e416f1661103373e64b7f833531579ace2b13186a99e"),
    ("persistence[1].last.move_attempts_with_barrier_neighbor_by_reader_state", "191d0968bb58744a9cec80677775a15322b928b89573e0a5e6da1c4017f39d33"),
    ("persistence[1].last.moves_attempted_total", "396b8e65a84afe48d62b470e74299638c2d9144bafba47b6027bf1b388010dbd"),
    ("persistence[1].last.moves_blocked_avoidable_by_reader_state", "fe44ad35f22df37a5f3ce45288068f1378c9efe8079f5295815243956f89ce2f"),
    ("persistence[1].last.moves_blocked_barrier_total", "bbb965ab0c80d6538cf2184babad2a564a010376712012bd07b0af92dcd3097d"),
    ("persistence[1].last.moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "a07ee681d7219141e93a71136033dc2b22be5cf993f2f617e8da1a3b9f6617dd"),
    ("persistence[1].last.moves_blocked_total_by_cause", "41fb3e429d021560ae42380b32eaa614ddbc517d95b537f8173d232d616b30d6"),
    ("persistence[1].last.occupancy_grid", "0770010ba19c3cc7da23e5c97f782bd701f5f8acb3b60b74bd1a70d54fa59529"),
    ("persistence[1].last.plasticity_census", "148d0a54b2ace0796657d6b8f699e7c8ff72e6d861ecd5a59a069ea0d55a999b"),
    ("persistence[1].last.population", "35135aaa6cc23891b40cb3f378c53a17a1127210ce60e125ccf03efcfdaec458"),
    ("persistence[1].last.sensor_census", "366ab7b6a9bd117fa742c107f79925f0ce7c20371c1ad8627be361cf53973f03"),
    ("persistence[1].last.shannon_entropy_nats", "1311ba80cc10eb99b22043432cd684221a7af161029fde42b56cf30a27d136e3"),
    ("persistence[1].last.shares", "2196f56a7f0701a66e499580ab1d9fbf4527972a4e951a17dbc23046193329aa"),
    ("persistence[1].last.surviving_founder_clade_count", "6f4b6612125fb3a0daecd2799dfd6c9c299424fd920f9b308110a2c1fbd8f443"),
    ("persistence[1].last.tick", "811786ad1ae74adfdd20dd0372abaaebc6246e343aebd01da0bfc4c02bf0106c"),
    ("persistence[1].last.typed_eats_total", "a30a989e62a6a402575417ea1c9f7b0f34a33592b577bb36a12b7033d6acfc87"),
    ("persistence[1].samples", "e9b170f8fa7eab1202ab02aca1be26370452f207612d8c251f4a01813ea6295c"),
    ("persistence[2]", "4e3cdc4c026a6a74e9e1d99231037c9163740105b8cec08f726762ae0012053c"),
    ("persistence[2].last.births_total", "44cb730c420480a0477b505ae68af508fb90f96cf0ec54c6ad16949dd427f13a"),
    ("persistence[2].last.body", "0d5ff4f9a7155f4ff86aac8fe15ffef624e0501c6a530585bab680bb81907691"),
    ("persistence[2].last.bundles", "f8018c6a70b4a84c4ea5b185fe0a198d9bfe313d45062a344077d25df5cc8f18"),
    ("persistence[2].last.capacity", "162d92b0b85d709ea844638b501cc8a3dcc7aacbee9ec76d62dfac4132a9b87b"),
    ("persistence[2].last.food_density_total", "e1879681334e7e92a3ffdf4701c0256284cd20b53289bf84b3247f3ca57aad40"),
    ("persistence[2].last.grazed_cell_share", "212dd102e34247ddd4e7ac2b5d299d3ea206149942508adcc9a3d55a1a18f6fb"),
    ("persistence[2].last.grazing_modifier_mean", "391fd3f9b6ed0e8e757f0c19a83532104110867b51599f99fd68f414ef42bac7"),
    ("persistence[2].last.mean_energy", "79625b612c4f3369dc41d65212094d26e490d26a60f46c4acacdf8545fd58c8d"),
    ("persistence[2].last.mean_generation", "2f444b64abd4ee243acafd863480a20c555e98253925fcd49d0e8a3c1415e1ef"),
    ("persistence[2].last.mean_genome_size", "23fb162be3627055eca6d3a28a0c71cdac6db4cae8fdcf6e985191ead3b08c36"),
    ("persistence[2].last.mean_mesh_nodes", "45b767271c7afe402b235e5cfd8f7dc90c72d63de25ff4d34d59aa1597bf7843"),
    ("persistence[2].last.mean_wired_sinks", "70415e57c6707fe82ff4b9333a14bc1b4e0ff95c488498223ba50f4a3f29d911"),
    ("persistence[2].last.move_attempts_with_barrier_neighbor_by_reader_state", "b80db82691ebc1abfd2bd64e6ccc79baa4b49c53b8d46b93c3957af62903910e"),
    ("persistence[2].last.moves_attempted_total", "09dc1bb2b25a72c6a5deecbd211750ba6f81b0bd809a2475eefcad2c11ab9091"),
    ("persistence[2].last.moves_blocked_avoidable_by_reader_state", "bacef8a673cdcce235ce39a4c8c18eac90a1795f146b3b39b120a65477677b7d"),
    ("persistence[2].last.moves_blocked_barrier_total", "4a44dc15364204a80fe80e9039455cc1608281820fe2b24f1e5233ade6af1dd5"),
    ("persistence[2].last.moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "cb221266e9cbb382506581815345a584a1a088549cefef97897afe9ffb545f43"),
    ("persistence[2].last.moves_blocked_total_by_cause", "fb1879d75a8fb64420c1f41660fc220b831851573d2a0e19b138cede060b8aa3"),
    ("persistence[2].last.occupancy_grid", "2a6ddeb499a49fdf0978350c101052c38c5b855c292afa1ea3f5e8b5bbc61960"),
    ("persistence[2].last.plasticity_census", "89012d090eccf4f1a617fad2a3941f05b63ef7db016a1a8ae26af33ceee6697a"),
    ("persistence[2].last.population", "25fc0e7096fc653718202dc30b0c580b8ab87eac11a700cba03a7c021bc35b0c"),
    ("persistence[2].last.sensor_census", "151b22c3e4d431098d745de5983582878168ab2ceb3792f5d3d1d5243f840a93"),
    ("persistence[2].last.shannon_entropy_nats", "eaf2b4b4f3e748007b6cd59228e5e7250d5c650c9e5e8e53ea3b5e294527d71f"),
    ("persistence[2].last.shares", "ffc2ede3754436987d1c6eb3f3de760b3b052db2b4d40c92778828387943e041"),
    ("persistence[2].last.surviving_founder_clade_count", "785f3ec7eb32f30b90cd0fcf3657d388b5ff4297f2f9716ff66e9b69c05ddd09"),
    ("persistence[2].last.tick", "811786ad1ae74adfdd20dd0372abaaebc6246e343aebd01da0bfc4c02bf0106c"),
    ("persistence[2].last.typed_eats_total", "69676a6803c0de740cee449528abf60c631482d2634af0ad2521b61df7ecfda5"),
    ("persistence[2].samples", "f63ad1536c303d3cc111f404f51278573502d5c89d166e19b64c19e4b9b19fb4"),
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
    ("evolved_neighborhood", "14020dd18bcc45b814497cc2115d940e571204dd8d5b8d8f391dbab648c87ccb"),
    ("generation_distribution", "78759ebefd64bbe86da1a6b58e7a8b33839485ef7abbce24ad6b921e13ecb53b"),
    ("gestation", "5b3476658aae17b52c06058aafecc99b1a800b609d634211ab067762fa6fe523"),
    ("lineage_diversity", "87f75640c8fa7b1e176769020468016568dd14c5aaddd1c13a57584e60d0bbae"),
    ("memory_sensitivity", "eca8c579acc0cae4a9830ad20d9bb232e13d0d2528b8994799ce51499563544d"),
    ("neighborhood_read", "2ecd6dbe789e4c1114f337b9e74f5b6fe82d33e3b8b74319b9fbcd6afa27984e"),
    ("read_exposure", "4cbee6c66999823ccd216ddbb8ad295d5bc046066743d0ae02890ed8d42657f3"),
    ("sample", "af9a872c7f3ab5c888a443a4ff81896201545317e2ad8f4a1f3e6062f12701f7"),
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
    ("sample", "c3bc18bdfae8bfa5f042faa4868b85651e94abdd8a00041917712b5e718f44ee"),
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
