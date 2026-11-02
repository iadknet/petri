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
    ("cases[0].case", "2db223047d3e1e66c47a260da6c9f88646bc452bcbe9f820a1eef336488b3b7a"),
    ("cases[0].cognition", "d96608b0c732f3bf375e9d650dbbf56d65c7b50c0663f00e88c2fd099803b400"),
    ("cases[0].drift_depth", "d35912a3d48e067be4b556ffe167e8f90a2405e739cd1903b1b0fc06af7ff698"),
    ("cases[0].drives", "8fa737fb7c7e8067921a415d214547c293f2947a8a21619f0f4e82ef76c97034"),
    ("cases[0].energy_flows", "6984507897b323b3afea76902db4b77d3c8993e382ed67aa6778c390ea46905b"),
    ("cases[0].food_density_total", "52dcb8003ceaf561b1efe20d8e43b1b2d6c64d4b9f6d170338b660d510ad06f5"),
    ("cases[0].gestation", "07dcbd0e4ce59f0269f62d41d7d948f74b9cbc6eeac381600bcaef076f320af3"),
    ("cases[0].giving", "dc9dfbd44a34a86675c8c6ebb80b4ddd82783838104680df96142b26cce80cea"),
    ("cases[0].grazed_cell_share", "f7d51a4156b2f2ed26a80322b2b65711339ff271320a6120230d1986db8fa999"),
    ("cases[0].grazing_modifier_mean", "2fe22663c8d541b3cd532025a6aeaa35c5775562c7e4edfdfd5259f67a20dd89"),
    ("cases[0].input_use", "a45093584a34f8be581ea138863153993e2cd0dee9ceac0d96f8758aceb1ee27"),
    ("cases[0].mesh_dispatches_energy_exhausted_total", "5feceb66ffc86f38d952786c6d696c79c2dbc239dd4e91b46729d73a27fb57e9"),
    ("cases[0].mortality", "e54eca74941424e4ca7a2ff090558246447976cc6a33f5ec7d68944570589e78"),
    ("cases[0].move_attempts_with_barrier_neighbor_by_reader_state", "08ff183bb6c41c4cc56ea9399ae9bd537ffa5a39cdd71f6b4055977f1fb73820"),
    ("cases[0].moves_attempted_total", "94ad0b5b0a595b7eaafe9404423d8543b4c8dcfc26ecffb44f6894e2ca46fd61"),
    ("cases[0].moves_blocked_avoidable_by_reader_state", "dea232d64032b1cd655a2c147f2a9765d7b3cfcfbda0ee4808005121a6cfb676"),
    ("cases[0].moves_blocked_barrier_total", "5feceb66ffc86f38d952786c6d696c79c2dbc239dd4e91b46729d73a27fb57e9"),
    ("cases[0].moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "08ff183bb6c41c4cc56ea9399ae9bd537ffa5a39cdd71f6b4055977f1fb73820"),
    ("cases[0].moves_blocked_total_by_cause", "8cbe303366b8de37c3e61ad2f98fedcf77f1a099a90f100037b0124da8e7feef"),
    ("cases[0].mutation_effects", "7a90215897c767bdc1137bcc3260aee85323539b893f8813782a7f793f7b8fb6"),
    ("cases[0].mutation_outcome_summary", "0c4c394a3158c77dcfd8c6bd06c77755b6f42915a90f4d06f27218b734d07cb1"),
    ("cases[0].mutation_supply", "65192f30917bde3761e7b14dc9c4441c2c63b0af228dafb049213cc05daf78b5"),
    ("cases[0].mutation_value_totals_by_birth_edge_class", "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"),
    ("cases[0].mutation_value_totals_by_operator", "686bc54a2089b68ca2a3077943d38585a5ae6dfcbb67313dc13638005d6692c4"),
    ("cases[0].mutational_neighborhood", "78607875ff0113991f8d20378350ff3b26cd0d749c2f894d81247f6e42ad606c"),
    ("cases[0].neighborhood_read", "469d2c86164badee1e4d92f3225a1af281a6ff4c5ec4bc67bd00d0630e1ac292"),
    ("cases[0].predation", "9ecdde608453a8db80d2a45463c02cf31564f7300761ad47972d8b9aa8f56236"),
    ("cases[0].reachable_structure_size_distribution", "5611eb332e12d8308b42a151cfb15a562128761e731286f5b9be4d525aee7e84"),
    ("cases[0].reproductive_success_by_cognitive_class", "eccae5133cd3f4fca078eef42e8038f7113e4c455f8fd81dc6dc56137a7974f8"),
    ("cases[0].ring_rules", "6f2274c3c5e556b54596ab52d0466c188c1d28bec10cacf7378ececc3fe19f4c"),
    ("cases[0].surviving_clade_profiles", "62ea59b7468ff7c5ce4dab2d06c1e734c006ede02553b259dad0dbfe2e06f1a2"),
    ("cases[0].typed_eat_share", "02a93bda4e2e68b510052110c367661984400806d4bae4426470d0c0ca11ab52"),
    ("cases[0].typed_eats_failed_total", "3d5812abc84c11768aa73a732c85d75dbed439188f5bb3239e9b762ea31d9862"),
    ("cases[0].typed_eats_total", "14ecec56fe5216e14c61e0be2519ff5d38009bdadb132f759f5dad3599833cb4"),
    ("cases[1].action_attempts", "a7f27fcd87f0427e4c7376a1eac91f91315c647419949346da7b94cb32e0b169"),
    ("cases[1].avoidable_blocked_share_of_all_moves_by_reader_state", "29d96fa5f6fb03799ba9626a2906bd0c9e681fc55705918e9b60017e3093e07a"),
    ("cases[1].barrier_blocked_fraction_by_reader_state", "3155e4a22deaa4ee1eb2efa33ba5a71d8bd9630cc82062cbc8147a9e3adb6f7b"),
    ("cases[1].blocked_move_fraction", "7e104b3c2cffbb2fa63edaa17cfdc802ef272adc248ea030cfd90ba337cf3c55"),
    ("cases[1].case", "eeeeeef70b39e3ccd823fb69316970f9c8ae871d59ff6e7914887a14bea01aa9"),
    ("cases[1].cognition", "d3a9e9c40582e700ec53e4f75f752fa8bcd52cc29701b8d0b164874dd696ac3f"),
    ("cases[1].drift_depth", "feef28e33963dc58ac31cb082be3551129f730d0f96943b1b22b61691dfa6591"),
    ("cases[1].drives", "ba5603e6f3d3e6c8cde6ba628dc870f093048d21ab089a80c231d4c5a26e9d5f"),
    ("cases[1].energy_flows", "3f5b35c8d41f36dc641075ada15b086a803a14b62daffd877db950bf69893f54"),
    ("cases[1].food_density_total", "9c80e0c664c4cbd2f137a586df353edfbe9513f3d29d14e2c9f4285cee57335a"),
    ("cases[1].gestation", "67c5ceba1e7a22c92bd9e07576a131edadd01fc65ffc905eb5cc00812247c8d8"),
    ("cases[1].giving", "dc9dfbd44a34a86675c8c6ebb80b4ddd82783838104680df96142b26cce80cea"),
    ("cases[1].grazed_cell_share", "347c667e26958cd2b346be39efa9447388192d0db8d048e0d2c90e4b429b9e9e"),
    ("cases[1].grazing_modifier_mean", "7ad52f61dc2056f0019c6c0f6158fe58204c634002dc8c8b0d0be223672fedbb"),
    ("cases[1].input_use", "f731717f136536961485b03994982f834a8302ca74727d0bbee4d7cf73253176"),
    ("cases[1].mesh_dispatches_energy_exhausted_total", "5feceb66ffc86f38d952786c6d696c79c2dbc239dd4e91b46729d73a27fb57e9"),
    ("cases[1].mortality", "4c896bd315b49e6000bdb65c2b819168b115963a8410766457eecab00b1d8de3"),
    ("cases[1].move_attempts_with_barrier_neighbor_by_reader_state", "d64bec16e6e7070df48b56cdb7afd0390bc4d7680a46d9209c25577055078816"),
    ("cases[1].moves_attempted_total", "5183d65cc71ba70196e7c3e198e2fb8e58801107419dc052a9dc32379c90915a"),
    ("cases[1].moves_blocked_avoidable_by_reader_state", "ea30bb09a4fc6ca046f08cf6481b8a859221b08cb617cc67a18da129146fdf0a"),
    ("cases[1].moves_blocked_barrier_total", "6e4001871c0cf27c7634ef1dc478408f642410fd3a444e2a88e301f5c4a35a4d"),
    ("cases[1].moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "ad6d9ac4322ee4d99da769dcaba21f2bfc274bfbc2d5a5e454ce0686c34f0568"),
    ("cases[1].moves_blocked_total_by_cause", "d7fa48315d5c3910591d02b2951f0d7a81c73d5781d27c49e06fe9eb84b313a2"),
    ("cases[1].mutation_effects", "c1077e725fefa68a05a9c33e1c783b3da8a3996110de539642c78422371bc205"),
    ("cases[1].mutation_outcome_summary", "f49805b46bc1db599fad102a68d0a981ac1db89e9eaf42e1f6444b64c07102e0"),
    ("cases[1].mutation_supply", "bf0d6e51c532bedfc02e2bcf9947c4f934445056b350a8659b5f67b843c2539f"),
    ("cases[1].mutation_value_totals_by_birth_edge_class", "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"),
    ("cases[1].mutation_value_totals_by_operator", "4d9cb39f276d93f1cc489ec92fc74e369810f4567887c9aaade874d32f3c2002"),
    ("cases[1].mutational_neighborhood", "c319bfcbf5013961e9dbc56fa1642dacd6acf586c1d17403856503ef838d5549"),
    ("cases[1].neighborhood_read", "a486bb8ba9dd3cd2af6c03c70cc729b715403bf1157a7299e32be13fa2ca0eb0"),
    ("cases[1].predation", "9ecdde608453a8db80d2a45463c02cf31564f7300761ad47972d8b9aa8f56236"),
    ("cases[1].reachable_structure_size_distribution", "116271ba8c2c8c7222f996f8ec4b2ae92fe2b9d6516ad1d5aebdab86d12c20bd"),
    ("cases[1].reproductive_success_by_cognitive_class", "7eb9b42565c55ba8545a65e5eb5b73c90d4930216fc0c09699c46a657bb71ac9"),
    ("cases[1].ring_rules", "cb378e2d0e6997c5484b2c0f15c5ad9af54ea98c9db14c14e3e115b797d5ae41"),
    ("cases[1].surviving_clade_profiles", "1e8f96a23f03c8c869228cc4467d886e28b6aceb57929fae68d8866bd4069c86"),
    ("cases[1].typed_eat_share", "33ac4af3c426fa84e02f7af93d5ba56c214176cb2bfe8c16b14eed4f2b1e5c40"),
    ("cases[1].typed_eats_failed_total", "d0bca111f8628137adc4c16f123496dcdd1d590d06cb5d9acd68b39fe656fb97"),
    ("cases[1].typed_eats_total", "360cb6a16b1150faf4255a56bfd8931eb4e2b22392aec220586b5efdcb286583"),
    ("cases[2].action_attempts", "b85809cc5b6d8353191868c4f03d0e5213cd92e1f7e0cdea9f5b9a5f0341f23c"),
    ("cases[2].avoidable_blocked_share_of_all_moves_by_reader_state", "f350a43835c184e9239bce7857b14687a6169dc617e7a39dbb5d7cc124dcd88f"),
    ("cases[2].barrier_blocked_fraction_by_reader_state", "a4aadde8545cbc42efbd6783135f5e2f83b682b08173c1ec78356160ca102900"),
    ("cases[2].blocked_move_fraction", "79ad2f9441cfc1315d32af576bc6d54c5c02735969fd4f11a2ab12732e61b97d"),
    ("cases[2].case", "3fe4966dafeaf8d33f350645e49e1c969f491415013d10bd86c244291865a1a3"),
    ("cases[2].cognition", "46fb898aabc2b22827a0e986cd7cbf68ae50114db4652dc17447281f0f730033"),
    ("cases[2].drift_depth", "d35912a3d48e067be4b556ffe167e8f90a2405e739cd1903b1b0fc06af7ff698"),
    ("cases[2].drives", "b96aa85ebdb08d1ff232f2b04b05d82e34d27a9dae2e95f7555c8fdd48c81d20"),
    ("cases[2].energy_flows", "9f798081e5c78b0a1e3df412591df7c97ef3ce9506405beafa7dae0ab0ccc21c"),
    ("cases[2].food_density_total", "d104ff3e452262dd2aa3cdd3092fd1b2cfed9dad957f5a25ad2fda8e7e967352"),
    ("cases[2].gestation", "09b0760da1da76c164db2b4b646c5bb64022c2c13c6d12d56fad604c416799f5"),
    ("cases[2].giving", "dc9dfbd44a34a86675c8c6ebb80b4ddd82783838104680df96142b26cce80cea"),
    ("cases[2].grazed_cell_share", "d184cae00d008cb35c7a8706da6661a0ef4f202794a0f8eb1262c931f84828b7"),
    ("cases[2].grazing_modifier_mean", "e209f155d67843314a905bf93600e81ec1a7535e2ebc3608d41ab51f35c9923e"),
    ("cases[2].input_use", "a45093584a34f8be581ea138863153993e2cd0dee9ceac0d96f8758aceb1ee27"),
    ("cases[2].mesh_dispatches_energy_exhausted_total", "5feceb66ffc86f38d952786c6d696c79c2dbc239dd4e91b46729d73a27fb57e9"),
    ("cases[2].mortality", "52aadc5e43147b730d656047af187082b572247db978dfbad7c83c214658f81c"),
    ("cases[2].move_attempts_with_barrier_neighbor_by_reader_state", "b80db82691ebc1abfd2bd64e6ccc79baa4b49c53b8d46b93c3957af62903910e"),
    ("cases[2].moves_attempted_total", "2730a07b090013287fb53d7845830339ffac5eaac0ff7e4c6a25af6541d05620"),
    ("cases[2].moves_blocked_avoidable_by_reader_state", "937d5886981d6cb0113d7ed0e41db30441ccbd857dd979655644e636f935bd4a"),
    ("cases[2].moves_blocked_barrier_total", "4a44dc15364204a80fe80e9039455cc1608281820fe2b24f1e5233ade6af1dd5"),
    ("cases[2].moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "cb221266e9cbb382506581815345a584a1a088549cefef97897afe9ffb545f43"),
    ("cases[2].moves_blocked_total_by_cause", "c64a2cee4d6555ff004e60a1e8ea73a970c28087db3bc4f49c0bfa5e00329802"),
    ("cases[2].mutation_effects", "ffa7824a47aeb524eafb3296c5088e59a3bc142b8be8558c15e8ba36550f81e6"),
    ("cases[2].mutation_outcome_summary", "b7d0ca266a85d10007b539600e5e0009ce36bb5f56ea83499027c704d5579757"),
    ("cases[2].mutation_supply", "fb7cb89a7c29137b036b0b648ce0f85c85afa9f3bec3e49ac0c922835d500b05"),
    ("cases[2].mutation_value_totals_by_birth_edge_class", "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"),
    ("cases[2].mutation_value_totals_by_operator", "cd99441061e6d8a4e53564f9392a645688f8a44abd3b945e680d439437a3c02f"),
    ("cases[2].mutational_neighborhood", "dbef1a79abb87811cb2e0f5fbb61f72cb2ecb657c7e5c8b80bda53b14183950d"),
    ("cases[2].neighborhood_read", "aa30f51c643c3a4a82f8a3550df346f3f2089dbd2a5db870e9f6552dc327055f"),
    ("cases[2].predation", "9ecdde608453a8db80d2a45463c02cf31564f7300761ad47972d8b9aa8f56236"),
    ("cases[2].reachable_structure_size_distribution", "afe8c77f68f6d92d7379cdb7a6d1c8da1935875244ed609c0216f09e5f85d95e"),
    ("cases[2].reproductive_success_by_cognitive_class", "fd36c4ff6e6a30a6313d5b9ea17c201e19a3f1d906a6a877306721ba0e8830e3"),
    ("cases[2].ring_rules", "68251712dd60a0954a79c20767dd635963f73c01cbd6b37e85a3d1d1a70f931a"),
    ("cases[2].surviving_clade_profiles", "12443368eccf6f23e896ad739c5541e2e688aee54d19a038d4d325cae4a21431"),
    ("cases[2].typed_eat_share", "02a93bda4e2e68b510052110c367661984400806d4bae4426470d0c0ca11ab52"),
    ("cases[2].typed_eats_failed_total", "3d5812abc84c11768aa73a732c85d75dbed439188f5bb3239e9b762ea31d9862"),
    ("cases[2].typed_eats_total", "39403e18902e85f020a527069827362dcfad18259ae2fd17bea417cd1b528af7"),
    ("deterministic.graph_work_definition", "1d3f007229b10125cce1e6f6089410696bc4815f557e5dbcbf87fe6a8728f5f1"),
    ("deterministic.per_creature_tick", "755810a3eb15341b51ce41cc2c1307b13da2244c002ffafd5f02926f293b160c"),
    ("deterministic.per_seed", "922134460c804f84b50315205201d4fd4bc4b60e9622cd7f6e4019807dfb03cb"),
    ("deterministic.profile", "a2eff61ea4ca9547275d1becf71c33f22a9ad1e3dd7d9119228c58d6b13ea7da"),
    ("deterministic.totals", "403dbe5e475b8e3878b5c1188f6387288ee20af62ce7d86abe0f14341e2acb11"),
    ("goal_indicators.adaptive_novelty", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.births_per_100_ticks", "f831b4b69ee0dda17e9950f99c3edfff2a77dc6dbc1dc1f8e8a5ee8997e5f291"),
    ("goal_indicators.drift_depth", "45f46232a4e3bdaa55bc9e054a23c8cbb557da7fc7539203616c24aec11ed67f"),
    ("goal_indicators.evolutionary_activity", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.information_integration", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.learning_dependence", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.lineage_diversity", "2b1c434e5784c47114856c35045b2c2a4eeea532197cbe1ad187d8c276893089"),
    ("goal_indicators.memory_dependence", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.memory_sensitivity", "7d88b06a4b467482d21c0cf456b78dc8225fc7ed6757075030bd06eedd6c7d73"),
    ("goal_indicators.mutational_neighborhood", "45f46232a4e3bdaa55bc9e054a23c8cbb557da7fc7539203616c24aec11ed67f"),
    ("goal_indicators.prediction_dependence", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.reachable_structure_size_distribution", "a16f4ebe8918f334cb2efa6e2b43ef1716a4fbf9cd04e4c55fc7cbe9245d613b"),
    ("goal_indicators.reciprocal_interaction", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.strategy_causal_distinctness", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.strategy_count", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.structural_companions", "eaf558290c4e1666d4f90ac759f788b0d17fa29d00b904ca30d13af93c999382"),
    ("goal_indicators.temporal_memory_sensitivity", "a7be5ab2046275c25f89da682ea099bdfb409f8565c7861949590d4e66764ef3"),
    ("persistence[0]", "0521e1ca5a4d28b858faa56ea21c73bcd9e372790d2bf244bb7d51ffe2f12e98"),
    ("persistence[0].last.births_total", "8527a891e224136950ff32ca212b45bc93f69fbb801c3b1ebedac52775f99e61"),
    ("persistence[0].last.body", "23e32be2793156d8a949a2f169f9f9b48c4858f1b4ad5d89184d0ceee10db9ce"),
    ("persistence[0].last.bundles", "7ca6826c363779950f775dc54fe45ad08f34ab3332ca6a504adca67aa180c9c4"),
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
    ("persistence[0].last.plasticity_census", "293de81d9aa4c177800323d08418ada156e2e650ecd4f5b3d2cbd8f2f6414d71"),
    ("persistence[0].last.population", "c6f3ac57944a531490cd39902d0f777715fd005efac9a30622d5f5205e7f6894"),
    ("persistence[0].last.sensor_census", "4ddb1360e40d335ab701605c33b6d2789f9ee06bd93f219487d220e1fe942376"),
    ("persistence[0].last.shannon_entropy_nats", "96fc46340a7240f2ececc02066dcf7e8251578f013e08dca69e643f4c7cc9fb2"),
    ("persistence[0].last.shares", "b338fd897cca044a861640a2ee0009b9edb356793a5292e5e21d69c22526065d"),
    ("persistence[0].last.surviving_founder_clade_count", "c2356069e9d1e79ca924378153cfbbfb4d4416b1f99d41a2940bfdb66c5319db"),
    ("persistence[0].last.tick", "811786ad1ae74adfdd20dd0372abaaebc6246e343aebd01da0bfc4c02bf0106c"),
    ("persistence[0].last.typed_eats_total", "14ecec56fe5216e14c61e0be2519ff5d38009bdadb132f759f5dad3599833cb4"),
    ("persistence[0].samples", "2cf1728da2a58fc0de41f69265b637a78e63be867f90a8bc5df3815fbc6af438"),
    ("persistence[1]", "37e2865c21ae7963a599a0c6dc31226c23ea0b07eca6485529af01624d4aceb5"),
    ("persistence[1].last.births_total", "c6f3ac57944a531490cd39902d0f777715fd005efac9a30622d5f5205e7f6894"),
    ("persistence[1].last.body", "690244057c008c9bc3d89ae3a419d55ba38cebaa7eb429f1eaf2e352ff7ba4e3"),
    ("persistence[1].last.bundles", "54d2bb5b2e88a8201d7b8230cc46cf741f36ac9ec309c8bb5e36e7791445026d"),
    ("persistence[1].last.capacity", "dc4c068a1cc087c2e9eb071f0c77a2d79a934885b3eda5c7085e377cea07619b"),
    ("persistence[1].last.food_density_total", "9c80e0c664c4cbd2f137a586df353edfbe9513f3d29d14e2c9f4285cee57335a"),
    ("persistence[1].last.grazed_cell_share", "347c667e26958cd2b346be39efa9447388192d0db8d048e0d2c90e4b429b9e9e"),
    ("persistence[1].last.grazing_modifier_mean", "7ad52f61dc2056f0019c6c0f6158fe58204c634002dc8c8b0d0be223672fedbb"),
    ("persistence[1].last.mean_energy", "283ebd6a6a5c2dce53ee22b01bd5df7d0d0e3b2d385f2ce24b12b83b2e4a01ee"),
    ("persistence[1].last.mean_generation", "533053c69c8fcc6a4c1c7613a30665591ad49cf3a6d8705fcc2ded97147f7e37"),
    ("persistence[1].last.mean_genome_size", "fb8eb7d202ffb21f620f2d1d42ce3642aafc9f0fa956a05ac94910d468077a8d"),
    ("persistence[1].last.mean_mesh_nodes", "fee86b22424115327afe7c69f82d7fd6292f6a9a551eb49add62cff09443d91a"),
    ("persistence[1].last.mean_wired_sinks", "8c9f35a4c2c58d40dda1694b65bdf5d7134ca24df0cc038f95e66bccf95d6b34"),
    ("persistence[1].last.move_attempts_with_barrier_neighbor_by_reader_state", "d64bec16e6e7070df48b56cdb7afd0390bc4d7680a46d9209c25577055078816"),
    ("persistence[1].last.moves_attempted_total", "5183d65cc71ba70196e7c3e198e2fb8e58801107419dc052a9dc32379c90915a"),
    ("persistence[1].last.moves_blocked_avoidable_by_reader_state", "ea30bb09a4fc6ca046f08cf6481b8a859221b08cb617cc67a18da129146fdf0a"),
    ("persistence[1].last.moves_blocked_barrier_total", "6e4001871c0cf27c7634ef1dc478408f642410fd3a444e2a88e301f5c4a35a4d"),
    ("persistence[1].last.moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "ad6d9ac4322ee4d99da769dcaba21f2bfc274bfbc2d5a5e454ce0686c34f0568"),
    ("persistence[1].last.moves_blocked_total_by_cause", "d7fa48315d5c3910591d02b2951f0d7a81c73d5781d27c49e06fe9eb84b313a2"),
    ("persistence[1].last.occupancy_grid", "1116355a34ff021c29479f60774702b08c7b1ee516f6c3a733b4c405cb8f54c6"),
    ("persistence[1].last.plasticity_census", "06fd9f4926c59c2e20a32381c71ceb3c88297b791a4b555d6d348b078f2e3300"),
    ("persistence[1].last.population", "eb1e33e8a81b697b75855af6bfcdbcbf7cbbde9f94962ceaec1ed8af21f5a50f"),
    ("persistence[1].last.sensor_census", "87079d85ca92a00b70f977fb450085cdc7bfeb5912cef4a53e6b28568c230928"),
    ("persistence[1].last.shannon_entropy_nats", "198b6f1c519804736f087ac0eeb1b6c5dd5a698be1456e9269014dcb93a2bd92"),
    ("persistence[1].last.shares", "d03fec90826bccd5ef570c75eb0284e8370f937e7413e561e49a56603da5405d"),
    ("persistence[1].last.surviving_founder_clade_count", "f5ca38f748a1d6eaf726b8a42fb575c3c71f1864a8143301782de13da2d9202b"),
    ("persistence[1].last.tick", "811786ad1ae74adfdd20dd0372abaaebc6246e343aebd01da0bfc4c02bf0106c"),
    ("persistence[1].last.typed_eats_total", "360cb6a16b1150faf4255a56bfd8931eb4e2b22392aec220586b5efdcb286583"),
    ("persistence[1].samples", "8d76fa1d51f009f0228f512cf70d0e7e94ae54cad9104010aa06b4eb0b432aab"),
    ("persistence[2]", "30644f2158279ab11b4bde04ff204a5a986da1c327c04a5adf6528adb708c9d4"),
    ("persistence[2].last.births_total", "71ee45a3c0db9a9865f7313dd3372cf60dca6479d46261f3542eb9346e4a04d6"),
    ("persistence[2].last.body", "b54c0bf1adb67fe76cbda5f0d9d362126b7ec9fb23608b06018516663a342385"),
    ("persistence[2].last.bundles", "055b3d9ed14752795a906a6f397804ee230454e676a250e5bac8d63a676c1c84"),
    ("persistence[2].last.capacity", "7462ede7af2e3f7012b7dfc977f82793fbc9206d3db1a961fa33ab107b6a85db"),
    ("persistence[2].last.food_density_total", "d104ff3e452262dd2aa3cdd3092fd1b2cfed9dad957f5a25ad2fda8e7e967352"),
    ("persistence[2].last.grazed_cell_share", "d184cae00d008cb35c7a8706da6661a0ef4f202794a0f8eb1262c931f84828b7"),
    ("persistence[2].last.grazing_modifier_mean", "e209f155d67843314a905bf93600e81ec1a7535e2ebc3608d41ab51f35c9923e"),
    ("persistence[2].last.mean_energy", "5e9e08d409dca11f6c345c5111aa2f7e36ed19ede5f8e68454044dbc1196ffab"),
    ("persistence[2].last.mean_generation", "5ec3e26e2260692105e68c8382a7b2373cf533fe6a3e53d47bc42a510f4ade49"),
    ("persistence[2].last.mean_genome_size", "ef846df6dd14118e49b7ac217a088617b92849cbd0504a837377eb998f285dfa"),
    ("persistence[2].last.mean_mesh_nodes", "45b767271c7afe402b235e5cfd8f7dc90c72d63de25ff4d34d59aa1597bf7843"),
    ("persistence[2].last.mean_wired_sinks", "70415e57c6707fe82ff4b9333a14bc1b4e0ff95c488498223ba50f4a3f29d911"),
    ("persistence[2].last.move_attempts_with_barrier_neighbor_by_reader_state", "b80db82691ebc1abfd2bd64e6ccc79baa4b49c53b8d46b93c3957af62903910e"),
    ("persistence[2].last.moves_attempted_total", "2730a07b090013287fb53d7845830339ffac5eaac0ff7e4c6a25af6541d05620"),
    ("persistence[2].last.moves_blocked_avoidable_by_reader_state", "937d5886981d6cb0113d7ed0e41db30441ccbd857dd979655644e636f935bd4a"),
    ("persistence[2].last.moves_blocked_barrier_total", "4a44dc15364204a80fe80e9039455cc1608281820fe2b24f1e5233ade6af1dd5"),
    ("persistence[2].last.moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "cb221266e9cbb382506581815345a584a1a088549cefef97897afe9ffb545f43"),
    ("persistence[2].last.moves_blocked_total_by_cause", "c64a2cee4d6555ff004e60a1e8ea73a970c28087db3bc4f49c0bfa5e00329802"),
    ("persistence[2].last.occupancy_grid", "73c628cc44af9ab01a285576e65cbb176e5cba3b2801c4984108e1c1ab05fabf"),
    ("persistence[2].last.plasticity_census", "354546362881350522f875672b0cfc0e18a0913bbc111f6c1e74ad1af1ab33e7"),
    ("persistence[2].last.population", "25fc0e7096fc653718202dc30b0c580b8ab87eac11a700cba03a7c021bc35b0c"),
    ("persistence[2].last.sensor_census", "151b22c3e4d431098d745de5983582878168ab2ceb3792f5d3d1d5243f840a93"),
    ("persistence[2].last.shannon_entropy_nats", "70409cba2cebdd486245ad92f9407b8befb2e95742ac702f59b9603b290caa39"),
    ("persistence[2].last.shares", "24e2973fee3985df86e825c431bcc1f6133b79f921e820894fbeabfabe6669d1"),
    ("persistence[2].last.surviving_founder_clade_count", "785f3ec7eb32f30b90cd0fcf3657d388b5ff4297f2f9716ff66e9b69c05ddd09"),
    ("persistence[2].last.tick", "811786ad1ae74adfdd20dd0372abaaebc6246e343aebd01da0bfc4c02bf0106c"),
    ("persistence[2].last.typed_eats_total", "39403e18902e85f020a527069827362dcfad18259ae2fd17bea417cd1b528af7"),
    ("persistence[2].samples", "c6c2f87529a38f4bef2196f62f3e44fc40dfa1e85912b550850752e929a1618d"),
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
    ("evolved_neighborhood", "524b286d619b3832d4bd33f0970af8fd1f0dda891b27b9513eb3164e83e63066"),
    ("generation_distribution", "78759ebefd64bbe86da1a6b58e7a8b33839485ef7abbce24ad6b921e13ecb53b"),
    ("gestation", "5b3476658aae17b52c06058aafecc99b1a800b609d634211ab067762fa6fe523"),
    ("lineage_diversity", "87f75640c8fa7b1e176769020468016568dd14c5aaddd1c13a57584e60d0bbae"),
    ("memory_sensitivity", "eca8c579acc0cae4a9830ad20d9bb232e13d0d2528b8994799ce51499563544d"),
    ("neighborhood_read", "2ecd6dbe789e4c1114f337b9e74f5b6fe82d33e3b8b74319b9fbcd6afa27984e"),
    ("read_exposure", "4cbee6c66999823ccd216ddbb8ad295d5bc046066743d0ae02890ed8d42657f3"),
    ("sample", "af9a872c7f3ab5c888a443a4ff81896201545317e2ad8f4a1f3e6062f12701f7"),
    ("selected_cohort", "d3e6e994eb097de693c30186ec048750334dc2f67aebd2ac00d650718e22428a"),
    ("structural_companions", "0d14ef19eab906849017dd376c209ed6449e708aadf1f2a009d28e7e225239e1"),
    ("structure_size_distribution", "955569fe046d3bd5d9dea73b80e1a52040a8732fc21c6d10a606aab35eed773b"),
    ("surviving_clade_profiles", "57012d326dc10277adee70d0966c55b4eada17dee0146ca003753fc48e2c286b"),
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
    "98920fc74301b90e89cad6b191383b430689f9f459025540f3b484aa5c4777e2",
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
