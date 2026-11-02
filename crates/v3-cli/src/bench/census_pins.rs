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
    ("cases[0].action_attempts", "2a68964ab59c6409dd053150898d765f8546d1c497db49941e8b39abd279672f"),
    ("cases[0].avoidable_blocked_share_of_all_moves_by_reader_state", "de0777cde05a97a9e510f1550b8d34e8bc8edc341aa8bebc9a0d412253632fda"),
    ("cases[0].barrier_blocked_fraction_by_reader_state", "36eaae82614253375a80d7b59562d8df5b9817d8b810c8d7dc734123d944f3c6"),
    ("cases[0].blocked_move_fraction", "134ec893e059d2380c05e49ed77ffad50690063fedb063b023c4f0026f89af68"),
    ("cases[0].case", "daa29e3af6b16bb943cd3ec2306abed8ba19e38c1ceae59d6bcafb07ff9b3565"),
    ("cases[0].cognition", "81dd181792f1209310f9223771ba20e2afb7893330e9d8e57d781ad317f0627a"),
    ("cases[0].drift_depth", "d22f46b6cf0d40a20d05ae6ec346043e9f25acfac4f26ce0920537aac2bf0f39"),
    ("cases[0].drives", "8fa737fb7c7e8067921a415d214547c293f2947a8a21619f0f4e82ef76c97034"),
    ("cases[0].energy_flows", "35149190c57306e5e5b249d490a302416a0dcbb7905f0962295d1c90a30264b3"),
    ("cases[0].food_density_total", "d4b175d4101eed957daf17890fcd76a6c7f04a1a2b9098a866f5dadb1a897b73"),
    ("cases[0].gestation", "c71076cfff3773da85750d4c5903ba5ff452d26aab5a42ae9422a63f1bd99f66"),
    ("cases[0].giving", "dc9dfbd44a34a86675c8c6ebb80b4ddd82783838104680df96142b26cce80cea"),
    ("cases[0].grazed_cell_share", "97ce26553fd78de50c5b8a3abeffcd1dd34f90ff70404c18def34b71c29ccdfd"),
    ("cases[0].grazing_modifier_mean", "cf9c09c89cdab009ebbddd924d6d975def4a65f516cc2dab5e4a04fb21326411"),
    ("cases[0].input_use", "a45093584a34f8be581ea138863153993e2cd0dee9ceac0d96f8758aceb1ee27"),
    ("cases[0].mesh_dispatches_energy_exhausted_total", "5feceb66ffc86f38d952786c6d696c79c2dbc239dd4e91b46729d73a27fb57e9"),
    ("cases[0].mortality", "67b6cb92d06d3a17e1f9f47ee7e8672f584f4a11e69c238342ce74338cb68cf7"),
    ("cases[0].move_attempts_with_barrier_neighbor_by_reader_state", "08ff183bb6c41c4cc56ea9399ae9bd537ffa5a39cdd71f6b4055977f1fb73820"),
    ("cases[0].moves_attempted_total", "5c06e46c5e47cfacad16ce1e37f17c09fdbc7072c567613e0b8112173f688a65"),
    ("cases[0].moves_blocked_avoidable_by_reader_state", "5cd32c43a0a761e2e2a9c5aec5d22a0f29956e7abff2077502cffa0466e93964"),
    ("cases[0].moves_blocked_barrier_total", "5feceb66ffc86f38d952786c6d696c79c2dbc239dd4e91b46729d73a27fb57e9"),
    ("cases[0].moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "08ff183bb6c41c4cc56ea9399ae9bd537ffa5a39cdd71f6b4055977f1fb73820"),
    ("cases[0].moves_blocked_total_by_cause", "e222bfe709d10312c34558933733bb8dd17647fed70afbc92d06bd37ca41585e"),
    ("cases[0].mutation_effects", "6c63cf70d140b1c5b187ce391263780b85571c1f13e5d79add012e9d7be35f47"),
    ("cases[0].mutation_outcome_summary", "b38742bcaec0a8011d1900f009f3e26a8797c07a7dead01cf375253f22fc20e1"),
    ("cases[0].mutation_supply", "5138e862fed71be6912b3c36fba487d45b4cfaf9273adfe4c0d41bdae438192c"),
    ("cases[0].mutation_value_totals_by_birth_edge_class", "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"),
    ("cases[0].mutation_value_totals_by_operator", "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"),
    ("cases[0].mutational_neighborhood", "a0922098db11beddc998be5eca84fc70acccf0e15b3a26370822ac1281c6ac1c"),
    ("cases[0].neighborhood_read", "fb4941b318a010b290d14778ac89e0eac9fcee63f779a5f31f99d687b0a92095"),
    ("cases[0].predation", "9ecdde608453a8db80d2a45463c02cf31564f7300761ad47972d8b9aa8f56236"),
    ("cases[0].reachable_structure_size_distribution", "e27bf527d2c553afbbe9eb289374f3c295674c8122580a32c9e628778dec40fb"),
    ("cases[0].reproductive_success_by_cognitive_class", "3d6049994a146f498f133dfbd33f93f135314ad4ee908449205a790e6ee12c4b"),
    ("cases[0].ring_rules", "2cb77ca8733ae610f0b1cfa0b86fd65b8c36dfdb17c9f85a3627580680647f55"),
    ("cases[0].surviving_clade_profiles", "131c56c91db1b1f49ca2266c6fdc7d5f222cbe8b99aec3b6d4045288da4d755e"),
    ("cases[0].typed_eat_share", "02a93bda4e2e68b510052110c367661984400806d4bae4426470d0c0ca11ab52"),
    ("cases[0].typed_eats_failed_total", "3d5812abc84c11768aa73a732c85d75dbed439188f5bb3239e9b762ea31d9862"),
    ("cases[0].typed_eats_total", "8ada8db46d26aa873c1f1e74568b2b21a952c0cbefd7a2d7e66be05bcd0d9870"),
    ("cases[1].action_attempts", "a672a869ac170cb97c98b86849de74268f818546b83df56c582e226c5bd1245b"),
    ("cases[1].avoidable_blocked_share_of_all_moves_by_reader_state", "2954d3ffb400109033eb9b03fe1562bb163e6798a7151036cd33e07ced1c95cf"),
    ("cases[1].barrier_blocked_fraction_by_reader_state", "4ff5d7761c87837921433f4707b5fe6d0cc06b821dd928fedfe4336456dfdede"),
    ("cases[1].blocked_move_fraction", "e5f6ea5898e0448c844826d34bb91ebc1cf62a45f2cbbf3cc9980ad3247d38b3"),
    ("cases[1].case", "d52e5a3b0c751967b3e3c3de89b090ba73dcfd5935935ca8ae07444c3de06e9b"),
    ("cases[1].cognition", "eb6cf1d1c5cdf169d06dbeccebd8860591b98ac502542c783cffb0ae170c80f7"),
    ("cases[1].drift_depth", "78cc50ef2252c71c092c8d8d228ebf91e1f63667001236f2a2a1dbfd93a0b433"),
    ("cases[1].drives", "ba5603e6f3d3e6c8cde6ba628dc870f093048d21ab089a80c231d4c5a26e9d5f"),
    ("cases[1].energy_flows", "c4fa70119786d1cebc4479da5c9120b577b45ff96a6c106f7c72b601ae32d0ec"),
    ("cases[1].food_density_total", "ac48d2d50a16ffe4a10ef87b3aa493ad2af35c5e62a6ea5b9a0e250949c78168"),
    ("cases[1].gestation", "6bfd264208c894e1f59061261abed4a16dd8060ffe046cf8e4b89efedf4c22f4"),
    ("cases[1].giving", "dc9dfbd44a34a86675c8c6ebb80b4ddd82783838104680df96142b26cce80cea"),
    ("cases[1].grazed_cell_share", "99a4992ace7ed1598d2e039e6b27ea38bf50a746083bc22d2f053b76e99ba76b"),
    ("cases[1].grazing_modifier_mean", "8c69a802856206ae6447d9ede1f42596244daf03ea2270d6a5d2371d3a441d59"),
    ("cases[1].input_use", "ce139505bd2ab374657b40af6acc5d6cd8668577e775ccb659c99af44724908e"),
    ("cases[1].mesh_dispatches_energy_exhausted_total", "5feceb66ffc86f38d952786c6d696c79c2dbc239dd4e91b46729d73a27fb57e9"),
    ("cases[1].mortality", "e1e4c02f5e33b411253351a7578a096fd4040dbb74cbf4be7f356f42c14113ad"),
    ("cases[1].move_attempts_with_barrier_neighbor_by_reader_state", "cefc02c1f4d6674171241807d164d2783fe85db9def2c9ce7dabe3af11b4d4ce"),
    ("cases[1].moves_attempted_total", "7bccba2d3a3f262c49961b3c63e8128240c44670acf206827a0a949da356eb6d"),
    ("cases[1].moves_blocked_avoidable_by_reader_state", "4223b01ea6832eb97261753a589ca625065a079f6e15438d999f06c0d6d58e02"),
    ("cases[1].moves_blocked_barrier_total", "ad48ff99415b2f007dc35b7eb553fd1eb35ebfa2f2f308acd9488eeb86f71fa8"),
    ("cases[1].moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "3538e8a83831713e0d46b0059d45398d5801f40be0be5e7c87a1e07517809367"),
    ("cases[1].moves_blocked_total_by_cause", "f7cd0508a47d54f080d854bd78536f3f60b66a9e407d2c300bbd8d0e37f0bd29"),
    ("cases[1].mutation_effects", "51a8e47755ab9a3d97bb575b687899195e815475b24dae4c8df88766ade6b95a"),
    ("cases[1].mutation_outcome_summary", "bc00fc399f68773ccdd9fad5b814678e1ee849b833b94f22698382b88ef68b3c"),
    ("cases[1].mutation_supply", "9ea71d0c023e82bcca9e345fba5ec4533ef7fe8b5c232d750a3dbefa6adb1736"),
    ("cases[1].mutation_value_totals_by_birth_edge_class", "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"),
    ("cases[1].mutation_value_totals_by_operator", "5845e13c63a290da15cfd714eb0d0771a7cce2d857dd4b608be0b69fc4bdf2ad"),
    ("cases[1].mutational_neighborhood", "cd0142838f26e9185ae035b15150ffe697c42b85f79d7c6f40fce4d071e4fe6d"),
    ("cases[1].neighborhood_read", "c7a0a074a57985bce4e54cbbb44ca5fc8743acb8981360d67762a67e18ac58c2"),
    ("cases[1].predation", "9ecdde608453a8db80d2a45463c02cf31564f7300761ad47972d8b9aa8f56236"),
    ("cases[1].reachable_structure_size_distribution", "dfa39f0a6d107f585548d373a35b4cf3802066bf167d9c6655591cb13a4c38f0"),
    ("cases[1].reproductive_success_by_cognitive_class", "2eae5db73593cd24853b7ffe86669bfec08b041f3cee2c429d2d1286c44e2ff3"),
    ("cases[1].ring_rules", "31674badf381f715e8a570908f79135575aba1ad4e919c5e4f54ec283dc5eb2f"),
    ("cases[1].surviving_clade_profiles", "53e129f6a21124c7dd2ac42daf49761e1b64f6dc067befc7c9542ed5e01ab046"),
    ("cases[1].typed_eat_share", "33ac4af3c426fa84e02f7af93d5ba56c214176cb2bfe8c16b14eed4f2b1e5c40"),
    ("cases[1].typed_eats_failed_total", "d0bca111f8628137adc4c16f123496dcdd1d590d06cb5d9acd68b39fe656fb97"),
    ("cases[1].typed_eats_total", "4ce6e4f41c4add9aaa50706817edca621be4caa7e52015fcaa8bb7aa0f9f51d5"),
    ("cases[2].action_attempts", "0028648f622ad37a846e63bb5a4889d108afaca748f9df2d517226d5afdba53d"),
    ("cases[2].avoidable_blocked_share_of_all_moves_by_reader_state", "095f4185deb156577069203101e11c2cfc3c739dc62f305b449852391fddb7cb"),
    ("cases[2].barrier_blocked_fraction_by_reader_state", "a4aadde8545cbc42efbd6783135f5e2f83b682b08173c1ec78356160ca102900"),
    ("cases[2].blocked_move_fraction", "d71fd1b54f9e3f0c341d2dc2b68392d871278f29f07e9ace25909ba27a55348d"),
    ("cases[2].case", "c69fa87a3ba7feab3cb209b026b239401bb27abaaa1a49d5de8b1b9287a1a507"),
    ("cases[2].cognition", "acb24791646f39c0f303bfd8d8013ad05890801f1b1a7e58897ab49a69eea844"),
    ("cases[2].drift_depth", "d22f46b6cf0d40a20d05ae6ec346043e9f25acfac4f26ce0920537aac2bf0f39"),
    ("cases[2].drives", "b96aa85ebdb08d1ff232f2b04b05d82e34d27a9dae2e95f7555c8fdd48c81d20"),
    ("cases[2].energy_flows", "3e7ee9be159c0cafc3456b66ae07177e7d39493356bed1086a9edcfde0e798f2"),
    ("cases[2].food_density_total", "2195a867ecf48906b0779bbf43d0fe36e76b4439700a6be34bfb7f6b0c8757f0"),
    ("cases[2].gestation", "ee64248c93187379f23ec9eafb6c0a730826139d72ac01e2369c75ee461998ab"),
    ("cases[2].giving", "dc9dfbd44a34a86675c8c6ebb80b4ddd82783838104680df96142b26cce80cea"),
    ("cases[2].grazed_cell_share", "41cf505132f0515cf0d5b727e2badde47d2850eac9b5f4b1edd8cdf88c0f040d"),
    ("cases[2].grazing_modifier_mean", "11d6017ab1f61d27a85bdd052c2fb079f7ef7fc5925f60960c5c4404d62eda45"),
    ("cases[2].input_use", "a45093584a34f8be581ea138863153993e2cd0dee9ceac0d96f8758aceb1ee27"),
    ("cases[2].mesh_dispatches_energy_exhausted_total", "5feceb66ffc86f38d952786c6d696c79c2dbc239dd4e91b46729d73a27fb57e9"),
    ("cases[2].mortality", "d98e2f85586acfa188e5d6a3d927b4321f82a5efd8e0660584651894710c1958"),
    ("cases[2].move_attempts_with_barrier_neighbor_by_reader_state", "b80db82691ebc1abfd2bd64e6ccc79baa4b49c53b8d46b93c3957af62903910e"),
    ("cases[2].moves_attempted_total", "09dc1bb2b25a72c6a5deecbd211750ba6f81b0bd809a2475eefcad2c11ab9091"),
    ("cases[2].moves_blocked_avoidable_by_reader_state", "937d5886981d6cb0113d7ed0e41db30441ccbd857dd979655644e636f935bd4a"),
    ("cases[2].moves_blocked_barrier_total", "4a44dc15364204a80fe80e9039455cc1608281820fe2b24f1e5233ade6af1dd5"),
    ("cases[2].moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "cb221266e9cbb382506581815345a584a1a088549cefef97897afe9ffb545f43"),
    ("cases[2].moves_blocked_total_by_cause", "c14e2fdf8985a581cbb399bfe37d0c2e5d5f6dfd1105ebb1847a8b4b739d6d6d"),
    ("cases[2].mutation_effects", "fea3bddba859bb064de475eedd1b068cbccb0ecb06384953e3cb04c8b5e018bb"),
    ("cases[2].mutation_outcome_summary", "e84acea06b0a0428f4b90943660e669bd021109a5c65c6eb36463bced5ef74bd"),
    ("cases[2].mutation_supply", "f2e5b73994dc2757783d4159c132630d72e1639c12dacf9e1e3515693db66d97"),
    ("cases[2].mutation_value_totals_by_birth_edge_class", "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"),
    ("cases[2].mutation_value_totals_by_operator", "c65c9ba77696580b9a6774c645c2afd66873ec17bf7b2166bb3a109efc23ea63"),
    ("cases[2].mutational_neighborhood", "2cfd42be9e7249a4c89bcfe4f4d4bdcb1a453573c0849df50c32b9820bf8ad62"),
    ("cases[2].neighborhood_read", "5c8a0db52faf7de359e2f8484781402ae336de3c6f7625777e4363c50cfc19f0"),
    ("cases[2].predation", "9ecdde608453a8db80d2a45463c02cf31564f7300761ad47972d8b9aa8f56236"),
    ("cases[2].reachable_structure_size_distribution", "f48dbd339457aff676b91d74aedfb0717780ce556bbc87daa32a10f3099a54c8"),
    ("cases[2].reproductive_success_by_cognitive_class", "1081bf8519ab0b56eb7795d313b7034ab6359c2938066c3bf2a7c7ce4885b80e"),
    ("cases[2].ring_rules", "68251712dd60a0954a79c20767dd635963f73c01cbd6b37e85a3d1d1a70f931a"),
    ("cases[2].surviving_clade_profiles", "8a8c3a180846c40baa11d83552feaa244324916916da7c13c6ad4257d1666c9d"),
    ("cases[2].typed_eat_share", "02a93bda4e2e68b510052110c367661984400806d4bae4426470d0c0ca11ab52"),
    ("cases[2].typed_eats_failed_total", "3d5812abc84c11768aa73a732c85d75dbed439188f5bb3239e9b762ea31d9862"),
    ("cases[2].typed_eats_total", "e419f64a5ce29ad213fcbebf4c3ce81b29a691afc8f1fcc6e45340828c5bf786"),
    ("deterministic.graph_work_definition", "1d3f007229b10125cce1e6f6089410696bc4815f557e5dbcbf87fe6a8728f5f1"),
    ("deterministic.per_creature_tick", "7d9032ebe4a60145f6bd2089cc8ed9367d36c89dd72589dcfa3c867c994bfd27"),
    ("deterministic.per_seed", "92748a88d938d15bcfe581552a9f1dba4739cbe80bd0a6b1f23c27f630386886"),
    ("deterministic.profile", "67b0ceecab23d6ad392c54c426c29b7eefe3e71c54be68b175a7e9aa459eb92b"),
    ("deterministic.totals", "3ee30aa578eeab84383baadab6d5eb6cb678dffc8dff3bf38c9ce56693140fb2"),
    ("goal_indicators.adaptive_novelty", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.births_per_100_ticks", "f831b4b69ee0dda17e9950f99c3edfff2a77dc6dbc1dc1f8e8a5ee8997e5f291"),
    ("goal_indicators.drift_depth", "45f46232a4e3bdaa55bc9e054a23c8cbb557da7fc7539203616c24aec11ed67f"),
    ("goal_indicators.evolutionary_activity", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.information_integration", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.learning_dependence", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.lineage_diversity", "2cff5d663c146b5e701cba946dd212cf6d2447575ab483fd6a4e4d71532264be"),
    ("goal_indicators.memory_dependence", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.memory_sensitivity", "7d88b06a4b467482d21c0cf456b78dc8225fc7ed6757075030bd06eedd6c7d73"),
    ("goal_indicators.mutational_neighborhood", "45f46232a4e3bdaa55bc9e054a23c8cbb557da7fc7539203616c24aec11ed67f"),
    ("goal_indicators.prediction_dependence", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.reachable_structure_size_distribution", "098397666ec33acaa40ff67e4def15b5e7df41730b7f75ed539fb762d03d7a92"),
    ("goal_indicators.reciprocal_interaction", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.strategy_causal_distinctness", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.strategy_count", "efcedfd579cea7078f98d2a8c06610c41b6edbaeb255d299a7e7ccd2fb74f42a"),
    ("goal_indicators.structural_companions", "a9f1ad079e18f6f66620e160519ef41dfbc5616181df8ebc4af8005e4c7bba11"),
    ("goal_indicators.temporal_memory_sensitivity", "a7be5ab2046275c25f89da682ea099bdfb409f8565c7861949590d4e66764ef3"),
    ("persistence[0]", "97d9701d8d014eef8c7c743561c2212a68ef611aa3b670ec2c7b625d5931d9ab"),
    ("persistence[0].last.births_total", "e629fa6598d732768f7c726b4b621285f9c3b85303900aa912017db7617d8bdb"),
    ("persistence[0].last.body", "a3a12842914b8e1e4cc91bdaa80b9fad1288db2266cff27ef9e38b8ff5e6c34a"),
    ("persistence[0].last.bundles", "778380141535682fcf3e7cac6d1165eb93fbafc9f059bfe03a16c570b0d5ba4f"),
    ("persistence[0].last.capacity", "b04ae863253ff4855acea323da3e5b32bca9377f11e0f0f038ddfadc34264b01"),
    ("persistence[0].last.food_density_total", "d4b175d4101eed957daf17890fcd76a6c7f04a1a2b9098a866f5dadb1a897b73"),
    ("persistence[0].last.grazed_cell_share", "97ce26553fd78de50c5b8a3abeffcd1dd34f90ff70404c18def34b71c29ccdfd"),
    ("persistence[0].last.grazing_modifier_mean", "cf9c09c89cdab009ebbddd924d6d975def4a65f516cc2dab5e4a04fb21326411"),
    ("persistence[0].last.mean_energy", "423a97e87c7b5bc36672474fe0ac6fd7764b68ff931edeaddc0135d53481a93e"),
    ("persistence[0].last.mean_generation", "5a434f5b3c718697f0aafa30f494ee555e31b59493e87c9d0a011e115a372e61"),
    ("persistence[0].last.mean_genome_size", "a34bcb7bf1d3c7f1a3a38d26f9a31befdb4246e60bc015ecd3061398f397ce0c"),
    ("persistence[0].last.mean_mesh_nodes", "ebc0ac73163fd4f596fc5f5667052554913fc6e3d845f007ce41557f6d951039"),
    ("persistence[0].last.mean_wired_sinks", "eeafb8bd7e5e6e87a38b8f6779bac255140a934917b6bbe8db216743a71f0977"),
    ("persistence[0].last.move_attempts_with_barrier_neighbor_by_reader_state", "08ff183bb6c41c4cc56ea9399ae9bd537ffa5a39cdd71f6b4055977f1fb73820"),
    ("persistence[0].last.moves_attempted_total", "5c06e46c5e47cfacad16ce1e37f17c09fdbc7072c567613e0b8112173f688a65"),
    ("persistence[0].last.moves_blocked_avoidable_by_reader_state", "5cd32c43a0a761e2e2a9c5aec5d22a0f29956e7abff2077502cffa0466e93964"),
    ("persistence[0].last.moves_blocked_barrier_total", "5feceb66ffc86f38d952786c6d696c79c2dbc239dd4e91b46729d73a27fb57e9"),
    ("persistence[0].last.moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "08ff183bb6c41c4cc56ea9399ae9bd537ffa5a39cdd71f6b4055977f1fb73820"),
    ("persistence[0].last.moves_blocked_total_by_cause", "e222bfe709d10312c34558933733bb8dd17647fed70afbc92d06bd37ca41585e"),
    ("persistence[0].last.occupancy_grid", "51f72335f1c952529011cfaaab620dfe6110a50445242b59b7de9e813b6e93d5"),
    ("persistence[0].last.plasticity_census", "be24812a002a8b169416edef5709f2e6e0ff3c525f0379995707a770f01f1e72"),
    ("persistence[0].last.population", "c6f3ac57944a531490cd39902d0f777715fd005efac9a30622d5f5205e7f6894"),
    ("persistence[0].last.sensor_census", "bbca680fd3309e47eae8b4044b6a0ba9111016319e09b6c9cc8d00ab09e44184"),
    ("persistence[0].last.shannon_entropy_nats", "6cd097988611125d1c82d8ab5891e7de4a4a9d635b3f29d656c25806373c0b4b"),
    ("persistence[0].last.shares", "2e15856489e73f58597041b6314836cb4172006be6118040f9962726be732c1e"),
    ("persistence[0].last.surviving_founder_clade_count", "c2356069e9d1e79ca924378153cfbbfb4d4416b1f99d41a2940bfdb66c5319db"),
    ("persistence[0].last.tick", "811786ad1ae74adfdd20dd0372abaaebc6246e343aebd01da0bfc4c02bf0106c"),
    ("persistence[0].last.typed_eats_total", "8ada8db46d26aa873c1f1e74568b2b21a952c0cbefd7a2d7e66be05bcd0d9870"),
    ("persistence[0].samples", "2d8fc7593ae717764cbfb0b3ced8439756c778b8e2acc8b1041129a7d0ff730f"),
    ("persistence[1]", "0ece6bdb3dfd71e6d4acba09b10cc018cbbb1b1642e278c71f50b333d26b74b4"),
    ("persistence[1].last.births_total", "c6f3ac57944a531490cd39902d0f777715fd005efac9a30622d5f5205e7f6894"),
    ("persistence[1].last.body", "2bf575df739bfe07c5574319a510af4db178394a346adb4f17328d9f2fcee72b"),
    ("persistence[1].last.bundles", "0aa525faf7680b0e8624b18a9b63c60c7d0efd83b73b66b7a20f12b496aa125f"),
    ("persistence[1].last.capacity", "b04ae863253ff4855acea323da3e5b32bca9377f11e0f0f038ddfadc34264b01"),
    ("persistence[1].last.food_density_total", "ac48d2d50a16ffe4a10ef87b3aa493ad2af35c5e62a6ea5b9a0e250949c78168"),
    ("persistence[1].last.grazed_cell_share", "99a4992ace7ed1598d2e039e6b27ea38bf50a746083bc22d2f053b76e99ba76b"),
    ("persistence[1].last.grazing_modifier_mean", "8c69a802856206ae6447d9ede1f42596244daf03ea2270d6a5d2371d3a441d59"),
    ("persistence[1].last.mean_energy", "2b0532a3728f07574f93b022481881a57ef241d96adc076f86e0dcdb67e8322e"),
    ("persistence[1].last.mean_generation", "ff6cb75578e42009480a1d39d5b2bd3e1d56b0453a36c9725e2950df4f616e38"),
    ("persistence[1].last.mean_genome_size", "53c6f97a9043a86e43a1a967279e1dfe0a0324eba1866c7fc12c4fcf07520d19"),
    ("persistence[1].last.mean_mesh_nodes", "fee86b22424115327afe7c69f82d7fd6292f6a9a551eb49add62cff09443d91a"),
    ("persistence[1].last.mean_wired_sinks", "a52282fcecac5b281b9c05cdc3bcf24d18d08458cdbd88ba0c8ba2b08c26610c"),
    ("persistence[1].last.move_attempts_with_barrier_neighbor_by_reader_state", "cefc02c1f4d6674171241807d164d2783fe85db9def2c9ce7dabe3af11b4d4ce"),
    ("persistence[1].last.moves_attempted_total", "7bccba2d3a3f262c49961b3c63e8128240c44670acf206827a0a949da356eb6d"),
    ("persistence[1].last.moves_blocked_avoidable_by_reader_state", "4223b01ea6832eb97261753a589ca625065a079f6e15438d999f06c0d6d58e02"),
    ("persistence[1].last.moves_blocked_barrier_total", "ad48ff99415b2f007dc35b7eb553fd1eb35ebfa2f2f308acd9488eeb86f71fa8"),
    ("persistence[1].last.moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "3538e8a83831713e0d46b0059d45398d5801f40be0be5e7c87a1e07517809367"),
    ("persistence[1].last.moves_blocked_total_by_cause", "f7cd0508a47d54f080d854bd78536f3f60b66a9e407d2c300bbd8d0e37f0bd29"),
    ("persistence[1].last.occupancy_grid", "bb2b83377b6b847b3c64754afdc3959319ef97c9f0d749262291a6348a8dc1a7"),
    ("persistence[1].last.plasticity_census", "eff601de46509712bac2b0fc94612553ee203d46dc6a506cbabf2256c8b24aa3"),
    ("persistence[1].last.population", "eb1e33e8a81b697b75855af6bfcdbcbf7cbbde9f94962ceaec1ed8af21f5a50f"),
    ("persistence[1].last.sensor_census", "dbac79a120970c88c131a966ffc5e32ba84b507f85ae010fe263fef0864a3f28"),
    ("persistence[1].last.shannon_entropy_nats", "370d57d63d75a3c547eaf0dbd56363ec825c3ce67586d78575198450920442db"),
    ("persistence[1].last.shares", "564749f34eaaa595a9525e14d21c5fc99796a27311e884ab9a7bfe1dc70ea8a1"),
    ("persistence[1].last.surviving_founder_clade_count", "785f3ec7eb32f30b90cd0fcf3657d388b5ff4297f2f9716ff66e9b69c05ddd09"),
    ("persistence[1].last.tick", "811786ad1ae74adfdd20dd0372abaaebc6246e343aebd01da0bfc4c02bf0106c"),
    ("persistence[1].last.typed_eats_total", "4ce6e4f41c4add9aaa50706817edca621be4caa7e52015fcaa8bb7aa0f9f51d5"),
    ("persistence[1].samples", "68160247ec91fb90d0d7b1b4ad1a6439b0495d59452a789665350529261f2454"),
    ("persistence[2]", "b04f1223dbb7898048e50dc73dc7cac49943f8a82449f6cb4ecf6a94c7dddf44"),
    ("persistence[2].last.births_total", "44cb730c420480a0477b505ae68af508fb90f96cf0ec54c6ad16949dd427f13a"),
    ("persistence[2].last.body", "3833450682c046dc9aea585c55b04604248a3ac6d5a221a12b901a2a359319e8"),
    ("persistence[2].last.bundles", "9f257cf1574b1ff7a631197ff6bdf4b312ced761f2fb04ab315d5c4ca44cdc56"),
    ("persistence[2].last.capacity", "b04ae863253ff4855acea323da3e5b32bca9377f11e0f0f038ddfadc34264b01"),
    ("persistence[2].last.food_density_total", "2195a867ecf48906b0779bbf43d0fe36e76b4439700a6be34bfb7f6b0c8757f0"),
    ("persistence[2].last.grazed_cell_share", "41cf505132f0515cf0d5b727e2badde47d2850eac9b5f4b1edd8cdf88c0f040d"),
    ("persistence[2].last.grazing_modifier_mean", "11d6017ab1f61d27a85bdd052c2fb079f7ef7fc5925f60960c5c4404d62eda45"),
    ("persistence[2].last.mean_energy", "ae4d35dfcaa1fb7040abfa786598d5860a370a849868648edf56d794d1eb4f70"),
    ("persistence[2].last.mean_generation", "2f444b64abd4ee243acafd863480a20c555e98253925fcd49d0e8a3c1415e1ef"),
    ("persistence[2].last.mean_genome_size", "60c7e7d1313793fe33e0615614f7e1dcd472c6b6aae2098a34ec870f8dda83c3"),
    ("persistence[2].last.mean_mesh_nodes", "c569df3c396e6d116fa76583fc6133136268521a83d530ce2d6cd7023a55a9f5"),
    ("persistence[2].last.mean_wired_sinks", "a140561d3e435ea6331054c16f5f7473b845aeba771310fee4a63239ffeeb845"),
    ("persistence[2].last.move_attempts_with_barrier_neighbor_by_reader_state", "b80db82691ebc1abfd2bd64e6ccc79baa4b49c53b8d46b93c3957af62903910e"),
    ("persistence[2].last.moves_attempted_total", "09dc1bb2b25a72c6a5deecbd211750ba6f81b0bd809a2475eefcad2c11ab9091"),
    ("persistence[2].last.moves_blocked_avoidable_by_reader_state", "937d5886981d6cb0113d7ed0e41db30441ccbd857dd979655644e636f935bd4a"),
    ("persistence[2].last.moves_blocked_barrier_total", "4a44dc15364204a80fe80e9039455cc1608281820fe2b24f1e5233ade6af1dd5"),
    ("persistence[2].last.moves_blocked_barrier_with_barrier_neighbor_by_reader_state", "cb221266e9cbb382506581815345a584a1a088549cefef97897afe9ffb545f43"),
    ("persistence[2].last.moves_blocked_total_by_cause", "c14e2fdf8985a581cbb399bfe37d0c2e5d5f6dfd1105ebb1847a8b4b739d6d6d"),
    ("persistence[2].last.occupancy_grid", "8daffc9cac313414b9a531aa838aa1385fdfe38341b2591bff28aaa304755e3f"),
    ("persistence[2].last.plasticity_census", "06a03e6b4dac6bdbed40e5e91bda329ea41ea19dac5b00a569cb7ed22325507e"),
    ("persistence[2].last.population", "25fc0e7096fc653718202dc30b0c580b8ab87eac11a700cba03a7c021bc35b0c"),
    ("persistence[2].last.sensor_census", "2e1df819ba5391822bc865f759d26497ab28c0a448ffbc639ff8824955123fe2"),
    ("persistence[2].last.shannon_entropy_nats", "a25cb1dfa7b022b379930e5c7aa5f570f53fd1ad3c302289a1e3f5cfb792585f"),
    ("persistence[2].last.shares", "00b16e3a72e9b7bd9ff268d009d6515b79c85cecb402408b62e30381519c7492"),
    ("persistence[2].last.surviving_founder_clade_count", "785f3ec7eb32f30b90cd0fcf3657d388b5ff4297f2f9716ff66e9b69c05ddd09"),
    ("persistence[2].last.tick", "811786ad1ae74adfdd20dd0372abaaebc6246e343aebd01da0bfc4c02bf0106c"),
    ("persistence[2].last.typed_eats_total", "e419f64a5ce29ad213fcbebf4c3ce81b29a691afc8f1fcc6e45340828c5bf786"),
    ("persistence[2].samples", "f944a09dcc54cffcbbc038503e9f9d9647818ae3a4e30c7089f4f81ea22d2323"),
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
    ("evolved_neighborhood", "a61a21050b015db3b0d1e60c224b808aada7788ee6305908b27a62dace125470"),
    ("generation_distribution", "78759ebefd64bbe86da1a6b58e7a8b33839485ef7abbce24ad6b921e13ecb53b"),
    ("gestation", "5b3476658aae17b52c06058aafecc99b1a800b609d634211ab067762fa6fe523"),
    ("lineage_diversity", "87f75640c8fa7b1e176769020468016568dd14c5aaddd1c13a57584e60d0bbae"),
    ("memory_sensitivity", "eca8c579acc0cae4a9830ad20d9bb232e13d0d2528b8994799ce51499563544d"),
    ("neighborhood_read", "e5c020d248724ec7afab088004919777b60402d14d5814cf8eeb04e915d96e50"),
    ("read_exposure", "c3134fc57f207e4a382f6736fddef105a5b85690be28031af7b6e01b4b3c2e88"),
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
    "756a2e1f6d9b9e9d209dd83a9c1fd9f5d2dfd670c9a0a4c5fac0857b7b4a6aee",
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
