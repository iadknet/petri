//! Storage and conversion tests use tiny sweeps, never measured baselines.
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use proptest::prelude::*;
use serde_json::{json, Value};
use v3_cli::bench::{self, artifacts};

/// Spawned binaries run with `--telemetry off` (T21.F05): no test exports or
/// depends on a stack. The flag exists only with the `telemetry` feature.
#[cfg(feature = "telemetry")]
const TELEMETRY_OFF: &[&str] = &["--telemetry", "off"];
#[cfg(not(feature = "telemetry"))]
const TELEMETRY_OFF: &[&str] = &[];

static NEXT: AtomicU64 = AtomicU64::new(0);

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "petri artifact test {} {}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}

fn synthetic_full_report() -> Vec<u8> {
    // Test-only schema fixture, not an ecological run. Literal decimal inputs
    // exercise historical JSON fidelity; omitted fields must stay unmeasured.
    include_bytes!("fixtures/synthetic-full-benchmark-v1.json").to_vec()
}

fn provenance() -> artifacts::ConversionProvenance {
    serde_json::from_value(json!({
        "verified_at": "2026-09-13T10:00:00Z",
        "converter": {"executable":"v3-cli", "arguments":["bench-summarize"],
                      "working_directory":"/tmp/converter"},
        "supplied_evidence": null
    }))
    .unwrap()
}

/// A committed summary names paths relative to the checkout that holds its
/// raw artifact, never by the absolute paths of the machine that wrote it.
fn assert_records_no_machine_paths(summary: &Value, dir: &Path) {
    let text = summary.to_string();
    for machine in [
        dir.to_path_buf(),
        dir.canonicalize().unwrap(),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")),
        std::env::temp_dir(),
    ] {
        let machine = machine.to_str().unwrap().trim_end_matches('/');
        assert!(!text.contains(machine), "summary records {machine}: {text}");
    }
}

fn world_source() -> Value {
    let mut raw: Value = serde_json::from_slice(&synthetic_full_report()).unwrap();
    let seed = raw["deterministic"]["per_seed"][0]["seed"].clone();
    let case = json!({"name":"test world", "seed":seed, "recipe_path":"test.json", "config_digest":"abc", "food_type_count":1});
    raw["deterministic"]["profile"]["name"] = json!("goal-worlds-v1");
    raw["deterministic"]["profile"]["cases"] = json!([case.clone()]);
    raw["deterministic"]["goal_indicators"]["cases"] = json!([{
        "case":case, "mutational_neighborhood":"Undefined", "drift_depth":"Undefined"
    }]);
    raw
}

#[test]
fn conversion_is_deterministic_hashes_exact_bytes_and_keeps_historical_unknowns() {
    assert_eq!(
        artifacts::sha256(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let dir = Temp::new();
    let path = dir.0.join("raw.json");
    let raw = synthetic_full_report();
    std::fs::write(&path, &raw).unwrap();
    let first = artifacts::summarize(&raw, &path, &provenance()).unwrap();
    let second = artifacts::summarize(&raw, &path, &provenance()).unwrap();
    assert_eq!(
        artifacts::summary_bytes(&first).unwrap(),
        artifacts::summary_bytes(&second).unwrap()
    );
    let source: Value = serde_json::from_slice(&raw).unwrap();
    let summary = serde_json::to_value(&first).unwrap();
    assert_eq!(summary["kind"], "petri-benchmark-summary");
    assert_eq!(summary["summary_version"], 2);
    assert_eq!(summary["environment"], source["environment"]);
    assert_eq!(summary["comparison"], source["comparison"]);
    assert_eq!(summary["raw"]["bytes"], raw.len());
    assert_eq!(summary["raw"]["sha256"], artifacts::sha256(&raw));
    assert_eq!(summary["raw"]["path"], "raw.json");
    assert_eq!(
        summary["conversion"]["converter"]["working_directory"],
        "<external>/converter"
    );
    assert_records_no_machine_paths(&summary, &dir.0);
    assert!(summary["measurement_evidence"]["command"].is_null());
    assert!(summary["measurement_evidence"]["cli_exit"].is_null());
    assert!(summary["measurement_evidence"]["thresholds"].is_null());
    assert!(summary["measurement_evidence"]["inheritance"].is_null());
    for claim in summary["claims"].as_array().unwrap() {
        assert_eq!(
            source.pointer(claim["pointer"].as_str().unwrap()).unwrap(),
            &claim["value"]
        );
        assert!(!claim["value"].is_object() && !claim["value"].is_array());
    }
    assert!(summary["claims"].as_array().unwrap().len() <= artifacts::MAX_CLAIMS);
    let mut differently_formatted = raw.clone();
    differently_formatted.push(b'\n');
    assert_ne!(
        artifacts::sha256(&raw),
        artifacts::sha256(&differently_formatted)
    );
}

#[test]
fn historical_absence_and_measured_zero_survive_projection() {
    let dir = Temp::new();
    let path = dir.0.join("raw.json");
    let mut raw: Value = serde_json::from_slice(&synthetic_full_report()).unwrap();
    raw["deterministic"]["goal_indicators"]["population_persistence"]["per_seed"][0]
        .as_object_mut()
        .unwrap()
        .remove("peak_population");
    raw["deterministic"]["goal_indicators"]["memory_sensitivity"] = json!("Undefined");
    let bytes = serde_json::to_vec(&raw).unwrap();
    std::fs::write(&path, &bytes).unwrap();
    let summary = artifacts::summarize(&bytes, &path, &provenance()).unwrap();
    assert!(
        summary.deterministic["goal_indicators"]["population_persistence"]["per_seed"][0]
            .get("peak_population")
            .is_none()
    );
    assert_eq!(
        summary.deterministic["goal_indicators"]["memory_sensitivity"],
        "Undefined"
    );
    assert_eq!(
        summary.deterministic["per_seed"],
        raw["deterministic"]["per_seed"]
    );
    assert_eq!(summary.deterministic["per_seed"][0]["final_population"], 0);
    assert_eq!(
        summary.deterministic["goal_indicators"]["population_persistence"]["per_seed"][0]
            ["final_population"],
        0
    );
    assert!(summary.environment.get("threads").is_none());
    // The page reads only case-level structure quantiles; the report-level
    // distribution is dropped and named.
    assert!(summary.deterministic["goal_indicators"]
        .get("reachable_structure_size_distribution")
        .is_none());
    assert!(summary.omitted_details.contains(
        &"deterministic.goal_indicators.reachable_structure_size_distribution".to_string()
    ));
}

#[test]
fn retained_float_readings_preserve_historical_numeric_values() {
    let dir = Temp::new();
    let raw_path = dir.0.join("raw.json");
    let raw = synthetic_full_report();
    std::fs::write(&raw_path, &raw).unwrap();
    let summary = artifacts::summarize(&raw, &raw_path, &provenance()).unwrap();
    let json = artifacts::summary_bytes(&summary).unwrap();
    let roundtrip: artifacts::Summary = serde_json::from_slice(&json).unwrap();
    assert_eq!(
        roundtrip.deterministic["per_seed"][0]["tick_zero_connectivity"]
            ["largest_component_fraction_of_passable"]
            .as_f64(),
        Some(0.9805590711984373)
    );
    assert_eq!(
        roundtrip.deterministic["per_seed"][1]["tick_zero_connectivity"]
            ["largest_component_fraction_of_passable"]
            .as_f64(),
        Some(0.9953555281754939)
    );
}

const GOAL_RECIPE_NAMES: [&str; 3] = ["orchards-in-grassland", "canyon-country", "confluence"];

fn resolve_checked_in_recipe(name: &str) -> v3_core::config::SimulationConfig {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../experiments/worlds/{name}.json"));
    let recipe = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    v3_cli::inspect::resolve_baseline_world(recipe, path.to_str().unwrap()).unwrap()
}

/// The `sha256:` digest of a config value in canonical (sorted-key) form.
fn value_digest(value: &serde_json::Value) -> String {
    let canonical =
        serde_json::to_vec(&v3_core::config::sort_json_keys_recursive(value.clone())).unwrap();
    format!("sha256:{}", artifacts::sha256(&canonical))
}

/// Undoes T28.F02 on the resolved goal recipes: removing Orchards' one
/// terrain entry, the boulder scatter, recovers the T28.F01 identities,
/// whose configs it returns.
fn undo_t28_f02(
    mut configs: [v3_core::config::SimulationConfig; 3],
) -> [v3_core::config::SimulationConfig; 3] {
    let orchards = &mut configs[0].world.terrain;
    assert_eq!(orchards.len(), 1, "Orchards' boulder scatter");
    orchards.clear();
    assert_eq!(
        configs.each_ref().map(v3_core::config::config_digest),
        [
            "sha256:01c84bac062e29a3d54325135f54eb122d51b44981d0ed5d6cc7fee1b358e92e",
            "sha256:ffa2133768eac62a68c0172774cb05668bd3f68ac1d8b4753752a42860f2e4f5",
            "sha256:1626d6260cd0dc571c2f61336e0c4348d5b61385cffdd3c03f3c84697aa35ac4",
        ]
    );
    configs
}

/// Undoes T28.F01 on the resolved goal recipes: removing
/// `energy.costs.handling_cost` and `energy.costs.load_per_slot` (both 0.05)
/// recovers the T29.F04 digests, whose values it returns.
fn undo_t28_f01(configs: [v3_core::config::SimulationConfig; 3]) -> [Value; 3] {
    let values = configs.map(|config| {
        let mut value = serde_json::to_value(config).unwrap();
        let costs = value["energy"]["costs"].as_object_mut().unwrap();
        for key in ["handling_cost", "load_per_slot"] {
            assert_eq!(costs.remove(key), Some(json!(0.05_f32)), "{key}");
        }
        value
    });
    assert_eq!(
        values.each_ref().map(value_digest),
        [
            "sha256:e70140ed1bf2b6e42d52722358be6f59be3434889d3ae20f0ae9fea58509f516",
            "sha256:fd139bf653c0995248d5d653e74e07744ca51bc551852f377944a9948b7e99c5",
            "sha256:4968edc24a08c5f184162015f4ef587145545dd8637f59b8cd8c2d83e9cffd8d",
        ]
    );
    values
}

/// Undoes T29.F04 on the T29.F04 values: removing
/// `mutation.body_per_unit_rate` (the sweep's 0.1) recovers the T29.F03
/// digests, whose values it returns.
fn undo_t29_f04(values: [Value; 3]) -> [Value; 3] {
    let values = values.map(|mut value| {
        let mutation = value["mutation"].as_object_mut().unwrap();
        assert_eq!(mutation.remove("body_per_unit_rate"), Some(json!(0.1)));
        value
    });
    assert_eq!(
        values.each_ref().map(value_digest),
        [
            "sha256:b608cd43f4d8e5689234545188b98038e2b9eebf1afae4b1869f62dfaaced80b",
            "sha256:c5102b6317c1e34835dd2d2dda26767c3879a911d4bc64f24e2926ea95755da3",
            "sha256:b04e7b79f2d079d6effddcbe3f88fd29098b058fa03eb8200f76b811b7d1d32d",
        ]
    );
    values
}

/// Undoes T29.F03 on the T29.F03 values: restoring
/// `mutation.per_unit_rate` `0.485 / 85` recovers the T29.F02 digests,
/// whose values it returns.
fn undo_t29_f03(values: [Value; 3]) -> [Value; 3] {
    let values = values.map(|mut value| {
        let mutation = value["mutation"].as_object_mut().unwrap();
        assert_eq!(
            mutation.insert("per_unit_rate".into(), json!(0.485 / 85.0)),
            Some(json!(0.485 / 87.0))
        );
        value
    });
    assert_eq!(
        values.each_ref().map(value_digest),
        [
            "sha256:bb8a5f0f04e12c6cca90d9184a7f23dae6a18f26c3ebc4110b9b4fa61f41d377",
            "sha256:38b8cae6a9a527fa5c5fa48148b55cd880c3e9a4d01e470ac51aa7f711f89153",
            "sha256:f8dd35e69e8387a382e5e380b1949dfc0e960b553cdeea72d72e0047222d072d",
        ]
    );
    values
}

/// Undoes T29.F02 on the T29.F02 values: restoring
/// `mutation.per_unit_rate` 0.0060625 (`0.485 / 80`) and the per-birth
/// `chance` 0.1 of `mutation.capacity` and `mutation.share` recovers the
/// T25.F11 digests, whose values it returns.
fn undo_t29_f02(values: [Value; 3]) -> [Value; 3] {
    let values = values.map(|mut value| {
        let mutation = value["mutation"].as_object_mut().unwrap();
        assert_eq!(
            mutation.insert("per_unit_rate".into(), json!(0.006_062_5)),
            Some(json!(0.485 / 85.0))
        );
        for scalar in ["capacity", "share"] {
            let block = mutation[scalar].as_object_mut().unwrap();
            assert_eq!(block.insert("chance".into(), json!(0.1f32)), None);
        }
        value
    });
    assert_eq!(
        values.each_ref().map(value_digest),
        [
            "sha256:b3fb34a7ae323de3c08dc0c57e944077277c90604c3b7462c7064cc1c894a764",
            "sha256:46e16952c441b6aca8ef46d5de4dfbcd607bb8e3a9cb470d6aa6ca4e45196c47",
            "sha256:d04db7abfa1e13e225d812bf6590d8e58a090609a77378762c2a8f089c9e5b36",
        ]
    );
    values
}

/// Undoes T25.F11 commit 3 on the T25.F11 values: re-inserting
/// `mutation.neutral_input_recruitment` at `WholeFamily` recovers the
/// T27.F03 digests, whose values it returns.
fn undo_t25_f11(values: [Value; 3]) -> [Value; 3] {
    let values = values.map(|mut value| {
        let mutation = value["mutation"].as_object_mut().unwrap();
        assert_eq!(
            mutation.insert("neutral_input_recruitment".into(), json!("WholeFamily")),
            None
        );
        value
    });
    assert_eq!(
        values.each_ref().map(value_digest),
        [
            "sha256:7f9c8d9fcf1bcb4afc2ed729c303a309c61d6fb51358a66844dd826e6427c1a0",
            "sha256:70d437d4810597f22966d17e6f8dc9edf13b81648e26c96c41501d6f1daf95ea",
            "sha256:fdbcbbc3b4280dc7e5e94bfcd9d27c0fc01d751235e5734b649dbea5fa45a5fb",
        ]
    );
    values
}

/// Undoes T27.F03 commit 3 on the goal recipes' T27.F03 values: removing
/// `exchange` and `mutation.share` and restoring `predation.steal_cost_rate`
/// at the effort rate recovers the T26.F02 digests, whose values it returns.
fn undo_t27_f03(values: [Value; 3]) -> [Value; 3] {
    let values = values.map(|mut value| {
        let exchange = value.as_object_mut().unwrap().remove("exchange").unwrap();
        assert!(value["mutation"]
            .as_object_mut()
            .unwrap()
            .remove("share")
            .is_some());
        value["predation"]["steal_cost_rate"] = exchange["effort_rate"].clone();
        value
    });
    assert_eq!(
        values.each_ref().map(value_digest),
        [
            "sha256:09bd4d5d686b314b1149c867858d64cf726310b61ba921f6e768c0df8c865f7f",
            "sha256:f9aca208e604ea0aa573cd562cd704d87c7c598ffa2a7524c084f7e7bbdc29a4",
            "sha256:bcfa2253f0c1ec68acd0916de78bdcad09e97f6f25e3a81d6d8cd66957c183d9",
        ]
    );
    values
}

/// Undoes T26.F02 on the goal recipes' T26.F02 values: removing
/// `energy.capacity` and `mutation.capacity` and restoring `max_energy` 200
/// recovers the T25.F08 digests, whose values it returns.
fn undo_t26_f02(values: [Value; 3]) -> [Value; 3] {
    let values = values.map(|mut value| {
        for block in ["energy", "mutation"] {
            assert!(value[block]
                .as_object_mut()
                .unwrap()
                .remove("capacity")
                .is_some());
        }
        value["energy"]["lifecycle"]["max_energy"] = json!(200.0);
        value
    });
    assert_eq!(
        values.each_ref().map(value_digest),
        [
            "sha256:62fcf74bafeb6ab75f0e1c882eeafce73720c892441d65872706cc6d14159f24",
            "sha256:3d595bef955f186a5ef59278bae6e741a233cc4bd7c4b989bfa77558a52d54b8",
            "sha256:e4d5bef9de074f0d1d1376c2f312c85c64c489fe6b484451948727a7bcbc5454",
        ]
    );
    values
}

/// Undoes T25.F08 commit 1 on the goal recipes' T25.F08 values:
/// re-inserting `mutation.structured_heritable_refinement: true` recovers the
/// T25.F02 commit-3 digests, whose values it returns.
fn undo_t25_f08(values: [Value; 3]) -> [Value; 3] {
    let values = values.map(|mut value| {
        assert_eq!(
            value["mutation"]
                .as_object_mut()
                .unwrap()
                .insert("structured_heritable_refinement".into(), json!(true)),
            None
        );
        value
    });
    assert_eq!(
        values.each_ref().map(value_digest),
        [
            "sha256:5ab6069b67f292606b2588fb6f7590c23a3ecc9705c02e5762a8048f4c6e8504",
            "sha256:87ad318819d883fffe44baba9c262d832399976ead911d5d1d49ec624e9bc6de",
            "sha256:b33044d50bf95be990c0d2fcd09af8c6685db5534e8b4b4dff71d3b284b3c559",
        ]
    );
    values
}

/// Undoes T25.F02 on the goal recipes' T25.F02 commit-3 values, asserting
/// the commit-2 digests between its two steps, and returns the
/// input-mechanism values: restoring the learning-cost knobs commit 3
/// deleted, then the rate 0.005 commit 2 replaced.
fn undo_t25_f02(values: [Value; 3]) -> [Value; 3] {
    let rate_values = values.map(|mut value| {
        let runtime = value["runtime"].as_object_mut().unwrap();
        for key in ["plasticity_update_cost", "reward_learning_cost"] {
            assert_eq!(runtime.insert(key.into(), json!(0.0)), None, "{key}");
        }
        value
    });
    assert_eq!(
        rate_values.each_ref().map(value_digest),
        [
            "sha256:091478b9b96e143f2b45e5405b7f7bb95e8184d60ca7bcc489dac2eff748f6a9",
            "sha256:d8248d44bd039920a0b2de4826f4b9a6a9c7d9d3fdbccace1a3d9b9eeedd2eaf",
            "sha256:f7832b60cdc1aea190e97b71cda498e19ce04d1744a6c254c2e7562969fa9e84",
        ]
    );
    rate_values.map(|mut value| {
        assert_eq!(
            value["mutation"]
                .as_object_mut()
                .unwrap()
                .insert("per_unit_rate".into(), json!(0.005)),
            Some(json!(0.006_062_5))
        );
        value
    })
}

/// These digests pin the fully resolved checked-in recipes. Intentional changes
/// to inherited production defaults must update them after repeated resolution.
/// T11.F20 re-pinned all three after two agreeing runs: the resolved
/// `MutationConfig` carries five keys fewer. The shared-food-copy removal
/// re-pinned all three: `world.food.shared` no longer carries
/// `initial_density`, `initial_coverage`, `fertility`, or `annealing`, and
/// re-adding those synced values reproduces the previous digests.
/// T20.F05 adds `mutation.structured_heritable_refinement: false`; removing only
/// that key must recover F04's digests. Then removing F04's
/// `mutation.neutral_input_recruitment: Off` must recover the pre-F04 digests,
/// preserving both historical precision guards. T03.F12 re-pinned all three
/// after two agreeing runs for `energy.lifecycle.gestation_ticks_per_founder_genome:
/// 1.0`; removing only that key recovers the T20.F05 digests. T16.F02
/// re-pinned all three after two agreeing runs: the resolved config drops
/// `energy.costs.failed_action_penalty` and `startup`, adds
/// `energy.costs.reproduce_attempt_cost: 0.05`, and `eat_cost` defaults to
/// 0.05; undoing exactly those recovers the T03.F12 digests.
/// The effort-cost defaults (2026-10-10) re-pinned all three after two
/// agreeing runs: `noop_cost` 0.4, `reproduce_attempt_cost` 1.0 and
/// `move_cost` 1.6; restoring 0.05, 0.05 and 0.2 recovers the T16.F02 digests.
/// The input-mechanism defaults (2026-10-12) re-pinned all three after two
/// agreeing runs: `mutation.structured_heritable_refinement` true and
/// `mutation.neutral_input_recruitment` WholeFamily; restoring false and Off
/// recovers the effort-cost digests.
/// T25.F02 commit 2 re-pinned all three after two agreeing runs:
/// `mutation.per_unit_rate` 0.0060625; restoring 0.005 recovers the
/// input-mechanism digests. T25.F02 commit 3 re-pinned all three after two
/// agreeing runs: the resolved `runtime` drops `plasticity_update_cost` and
/// `reward_learning_cost`; restoring both at 0.0 recovers the commit-2
/// digests. T25.F08 commit 1 re-pinned all three after two agreeing runs:
/// the resolved `MutationConfig` drops `structured_heritable_refinement`;
/// re-inserting it at `true` recovers the T25.F02 commit-3 digests.
/// T26.F02 re-pinned all three after two agreeing runs: the resolved config
/// adds `energy.capacity` and `mutation.capacity` and `max_energy` defaults
/// to 800; removing both blocks and restoring 200 recovers the T25.F08
/// digests. The T26.F02 sweep defaults (`move_cost_slope` 1.0,
/// `upkeep_per_unit` 0.002) re-pinned all three after two agreeing runs
/// (a1cd0097..., 10d72677..., 0f3d2bee...); restoring (0.5, 0.0005)
/// recovers them. T27.F03 commit 3 re-pinned all three after two agreeing
/// runs: the resolved config adds `exchange` and `mutation.share` and
/// `predation` drops `steal_cost_rate` (09bd4d5d..., f9aca208...,
/// bcfa2253...); [`undo_t27_f03`] recovers them. T25.F11 commit 3
/// re-pinned all three after two agreeing runs: the resolved
/// `MutationConfig` drops `neutral_input_recruitment` (7f9c8d9f... ->
/// b3fb34a7..., 70d437d4... -> 46e16952..., fdbcbbc3... -> d04db7ab...);
/// [`undo_t25_f11`] recovers them. T29.F02 re-pinned all three after two
/// agreeing runs: the resolved `mutation.per_unit_rate` is `0.485 / 85` and
/// `mutation.capacity` and `mutation.share` drop `chance` (b3fb34a7... ->
/// bb8a5f0f..., 46e16952... -> 38b8cae6..., d04db7ab... -> f8dd35e6...);
/// [`undo_t29_f02`] recovers them. T29.F03 re-pinned all three after two
/// agreeing runs: the resolved `mutation.per_unit_rate` is `0.485 / 87`
/// (bb8a5f0f... -> b608cd43..., 38b8cae6... -> c5102b63..., f8dd35e6... ->
/// b04e7b79...); [`undo_t29_f03`] recovers them. T29.F04 re-pinned all
/// three: the resolved `mutation` adds `body_per_unit_rate` at the sweep's
/// 0.1 (b608cd43... -> e70140ed..., c5102b63... -> fd139bf6..., b04e7b79... ->
/// 4968edc2...); [`undo_t29_f04`] recovers them. T28.F01 re-pinned all
/// three after two agreeing runs: the resolved `energy.costs` adds
/// `handling_cost` and `load_per_slot` at 0.05 (e70140ed... -> 01c84bac...,
/// fd139bf6... -> ffa21337..., 4968edc2... -> 1626d626...); [`undo_t28_f01`]
/// recovers them. T28.F02 re-pinned Orchards alone: its recipe gains one
/// terrain entry, the boulder scatter (01c84bac... -> 9b558be3...); Canyon
/// and Confluence hold. [`undo_t28_f02`] recovers it.
#[test]
fn checked_in_goal_recipe_identities_are_unchanged_by_json_precision() {
    let configs = GOAL_RECIPE_NAMES.map(resolve_checked_in_recipe);
    let actual = configs.each_ref().map(v3_core::config::config_digest);
    let resolved_again = GOAL_RECIPE_NAMES.map(resolve_checked_in_recipe);
    assert_eq!(
        actual,
        resolved_again
            .each_ref()
            .map(v3_core::config::config_digest),
        "checked-in recipe identities must agree across repeated resolution"
    );
    assert_eq!(
        actual,
        [
            "sha256:9b558be3585807f225c88df1a2fc9d3dd9ffb7b09c17d3b3720322cd582dc591",
            "sha256:ffa2133768eac62a68c0172774cb05668bd3f68ac1d8b4753752a42860f2e4f5",
            "sha256:1626d6260cd0dc571c2f61336e0c4348d5b61385cffdd3c03f3c84697aa35ac4",
        ]
    );

    let input_values = undo_t25_f02(undo_t25_f08(undo_t26_f02(undo_t27_f03(undo_t25_f11(
        undo_t29_f02(undo_t29_f03(undo_t29_f04(undo_t28_f01(undo_t28_f02(
            configs,
        ))))),
    )))));
    assert_eq!(
        input_values.each_ref().map(value_digest),
        [
            "sha256:896d889fe6c01f65db02a96d38d6d8caa55622b68fb28e1e6132b78f49ecac2d",
            "sha256:9044de717582124cab29ae2968dfc9f4347628a28c6d052a628de06ef9201c80",
            "sha256:c0f2746541353555fd285c95b41407833d4b272da67cf64c96d6e4350329bf30",
        ]
    );

    // Undoing the input-mechanism defaults recovers the effort-cost digests.
    let effort_values = input_values.map(|mut value| {
        let mutation = value["mutation"].as_object_mut().unwrap();
        assert_eq!(
            mutation.insert("structured_heritable_refinement".into(), json!(false)),
            Some(json!(true))
        );
        assert_eq!(
            mutation.insert("neutral_input_recruitment".into(), json!("Off")),
            Some(json!("WholeFamily"))
        );
        value
    });
    assert_eq!(
        effort_values.each_ref().map(value_digest),
        [
            "sha256:ff17c388774137ca48df2e21e7e0949f648c1aa6e04799f439cdae7772022a4b",
            "sha256:ece666508c5c6886b80afb723d4651e8092dad5bfcb40650d6873da798193210",
            "sha256:f1752c872a0e45ae9cd74787940be0b29bd38ae7f8c870a0c14c17d563f8c420",
        ]
    );

    // Undoing the effort-cost defaults recovers the T16.F02 digests.
    let t16_values = effort_values.map(|mut value| {
        let costs = value["energy"]["costs"].as_object_mut().unwrap();
        for (key, now, before) in [
            ("noop_cost", 0.4_f32, 0.05_f32),
            ("reproduce_attempt_cost", 1.0, 0.05),
            ("move_cost", 1.6, 0.2),
        ] {
            assert_eq!(
                costs.insert(key.into(), json!(f64::from(before))),
                Some(json!(f64::from(now))),
                "{key}"
            );
        }
        value
    });
    let t16 = t16_values.each_ref().map(value_digest);
    assert_eq!(
        t16,
        [
            "sha256:12ea63f7191ad3286011e06a2f068e6c15e208af0f875a4ea6eac71f274edf08",
            "sha256:6112372c8e990697cebbee72ec054d31b1f2c8c0485bc87159f9c28bf87e9db7",
            "sha256:39d3a045c89ff08b35ef87177a378c116f53b8394d60933f54fb5c1f6a14a843",
        ]
    );

    // Undoing T16.F02's config shape recovers the T03.F12 digests: restore
    // the retired penalty and its startup ramp at their old defaults, drop
    // `reproduce_attempt_cost`, and return `eat_cost` to 0.
    let f12_values = t16_values.map(|mut value| {
        let costs = value["energy"]["costs"].as_object_mut().unwrap();
        assert_eq!(
            costs.remove("reproduce_attempt_cost"),
            Some(json!(f64::from(0.05_f32)))
        );
        assert_eq!(
            costs.insert("eat_cost".into(), json!(0.0)),
            Some(json!(f64::from(0.05_f32)))
        );
        assert_eq!(
            costs.insert("failed_action_penalty".into(), json!(1.0)),
            None
        );
        let ramp = json!({"enabled": true, "start": 0.0, "end": 1.0, "target_tick": 62680});
        let startup = json!({"ramps": {"failed_action_penalty": ramp}});
        assert_eq!(
            value
                .as_object_mut()
                .unwrap()
                .insert("startup".into(), startup),
            None
        );
        value
    });
    let f12 = f12_values.each_ref().map(value_digest);
    assert_eq!(
        f12,
        [
            "sha256:b8be15d0615cd7f70edba6073025abf9412de28a3fc5debed35f79db87428620",
            "sha256:5375dc20a714a9e73397ca492bf155c4e4be6c0b23d8bb70bddec3b9bfc5d5c6",
            "sha256:441f348222578888e41be99c4f4924a91809b4ef50c55dcd6de80b91cc37586d",
        ]
    );

    let f05_values = f12_values.map(|mut value| {
        assert_eq!(
            value["energy"]["lifecycle"]
                .as_object_mut()
                .unwrap()
                .remove("gestation_ticks_per_founder_genome"),
            Some(json!(1.0))
        );
        value
    });
    let f05 = f05_values.each_ref().map(value_digest);
    assert_eq!(
        f05,
        [
            "sha256:916c9ffd3dfd0de0577217711c993f40846262ea0e189320706d307d3874693d",
            "sha256:2dac898152631d05ad357c4c3dca29ab8dcdcdd37a332cb6d9d95e42d4a85204",
            "sha256:813a1bc206d1d1f8b04935607d38f6c63a0a87d97133cbc7583fa0e5ff34432e",
        ]
    );

    let f04_values = f05_values.map(|mut value| {
        assert_eq!(
            value["mutation"]
                .as_object_mut()
                .unwrap()
                .remove("structured_heritable_refinement"),
            Some(json!(false))
        );
        value
    });
    let f04 = f04_values.each_ref().map(value_digest);
    assert_eq!(
        f04,
        [
            "sha256:8cb8f2c380cf15e9fba49ed516049e95aaf07550934ba23bc4852fa972db1d71",
            "sha256:8d38b0ff8e5d89815acbb140a2c3e5b7d9b375df30e00fc8c582a6e8b8aabb2b",
            "sha256:34b545451858645292182698ad2f116192ef08f0b03bd5c783842da4fe1f3b1d",
        ]
    );

    let historical = f04_values.map(|mut value| {
        assert_eq!(
            value["mutation"]
                .as_object_mut()
                .unwrap()
                .remove("neutral_input_recruitment"),
            Some(json!("Off"))
        );
        value_digest(&value)
    });
    assert_eq!(
        historical,
        [
            "sha256:7f91cd5ccb476cc4013e8dc3fe5f050dcf159f39dce621be55a92fdc0aac47ff",
            "sha256:88ef5abaec2d99ba5934e517dcdd045344b73a4c73149f90133f8fb4f692e7b4",
            "sha256:48722f834746b54ff6964afdb406dc69e321fa2946ebf4571d6977a609bba9b2",
        ]
    );
}

/// The synthetic report with a living checkpoint carrying the readings
/// T27.F02 added: a `sensor_census` world-input `read`, a `bundles-v3`
/// wiring's `sources` and the `signals` block.
fn t27_f02_source() -> Value {
    let mut raw: Value = serde_json::from_slice(&synthetic_full_report()).unwrap();
    let sample = &mut raw["deterministic"]["goal_indicators"]["population_persistence"]["per_seed"]
        [1]["samples"][0];
    sample["sensor_census"] = json!({
        "world_inputs": [{"key": "FoodHere:0", "creatures": 1, "read": 1}],
        "decision_inputs": [],
        "creatures_reading_shared_memory": 0,
        "creatures_with_stateful_node": 0,
        "creatures_with_any_stateful_read": 0,
    });
    sample["bundles"] = json!({
        "version": "bundles-v3", "creatures": 1, "carriers": 1,
        "wirings": {"plain": {"bundles": 1, "genomic_nonzero": 1, "members": 16,
            "own_nonzero": 0, "unreachable": 0,
            "sources": {"NearbyCreature": {"bundles": 1, "genomic_nonzero": 1, "members": 16}}}},
        "created": {}, "rows": [], "learning": {},
    });
    sample["signals"] = json!({"version": "signals-v1", "creatures": 1, "channels": [
        {"channel": 0, "writers": 1, "nonzero": 1, "mean": "0.250000",
         "variance": "0.000000", "writes": 3}]});
    raw
}

/// Undoes T27.F02 on a full report's checkpoints: removing every world-input
/// `read`, every bundle wiring's `sources` (back to `bundles-v2`) and the
/// `signals` block recovers the report shape written before T27.F02.
fn undo_t27_f02(mut raw: Value) -> Value {
    for seed in raw["deterministic"]["goal_indicators"]["population_persistence"]["per_seed"]
        .as_array_mut()
        .unwrap()
    {
        for sample in seed["samples"].as_array_mut().unwrap() {
            let sample = sample.as_object_mut().unwrap();
            if let Some(census) = sample.get_mut("sensor_census") {
                for row in census["world_inputs"].as_array_mut().unwrap() {
                    assert!(row.as_object_mut().unwrap().remove("read").is_some());
                }
            }
            if let Some(bundles) = sample.get_mut("bundles") {
                bundles["version"] = json!("bundles-v2");
                for wiring in bundles["wirings"].as_object_mut().unwrap().values_mut() {
                    assert!(wiring.as_object_mut().unwrap().remove("sources").is_some());
                }
            }
            sample.remove("signals");
        }
    }
    raw
}

/// The T27.F02 readings of the living checkpoint of `deterministic`:
/// `read`, `sources` and `signals`, each `None` where absent.
fn t27_f02_readings(deterministic: &Value) -> [Option<Value>; 3] {
    let sample =
        &deterministic["goal_indicators"]["population_persistence"]["per_seed"][1]["samples"][0];
    [
        sample["sensor_census"]["world_inputs"][0]
            .get("read")
            .cloned(),
        sample["bundles"]["wirings"]["plain"]
            .get("sources")
            .cloned(),
        sample.get("signals").cloned(),
    ]
}

/// A report written before T27.F02 loads, compares and converts, and each
/// of its absent T27.F02 readings stays absent through the typed report and
/// the summary rather than becoming a default; the current shape keeps them.
#[test]
fn t27_f02_readings_stay_absent_in_a_report_that_predates_them() {
    let current = t27_f02_source();
    let historical = undo_t27_f02(current.clone());
    for (source, present) in [(current, true), (historical, false)] {
        let dir = Temp::new();
        let raw_path = dir.0.join("raw.json");
        let summary_path = dir.0.join("summary.json");
        let raw = serde_json::to_vec(&source).unwrap();
        std::fs::write(&raw_path, &raw).unwrap();
        let report: bench::Report = serde_json::from_slice(&raw).unwrap();
        let typed = serde_json::to_value(&report).unwrap();
        artifacts::convert(&raw_path, &summary_path, &provenance()).unwrap();
        let summary: Value =
            serde_json::from_slice(&std::fs::read(&summary_path).unwrap()).unwrap();
        let stored = t27_f02_readings(&source["deterministic"]);
        assert!(stored.iter().all(|reading| reading.is_some() == present));
        assert_eq!(t27_f02_readings(&summary["deterministic"]), stored);
        // The typed report keeps `read` and `sources` as stored; it writes an
        // absent `signals` as `null`, as it writes every absent sample block,
        // which is why conversion projects the stored JSON.
        let [read, sources, signals] = t27_f02_readings(&typed["deterministic"]);
        assert_eq!([read, sources], [stored[0].clone(), stored[1].clone()]);
        assert_eq!(signals, stored[2].clone().or(Some(Value::Null)));
        assert!(assert_offline_reference_parity(
            &report,
            &raw_path,
            &summary_path
        ));
    }
}

/// Every checked-in goal world carries grazing at the production defaults
/// without a recipe edit (T02.F04).
#[test]
fn checked_in_goal_recipes_resolve_with_grazing_enabled_at_production_defaults() {
    let defaults = v3_core::config::GrazingConfig::default();
    assert!(defaults.enabled);
    for name in GOAL_RECIPE_NAMES {
        let config = resolve_checked_in_recipe(name);
        assert_eq!(config.world.food.shared.grazing, defaults, "{name}");
    }
}

#[test]
fn stored_summary_compares_without_raw_and_rejects_bad_versions() {
    let dir = Temp::new();
    let raw_path = dir.0.join("raw.json");
    let summary_path = dir.0.join("summary.json");
    let raw = synthetic_full_report();
    std::fs::write(&raw_path, &raw).unwrap();
    let current: bench::Report = serde_json::from_slice(&raw).unwrap();
    let expected = bench::compare_against_path(&current, &raw_path).unwrap();
    let summary = artifacts::summarize(&raw, &raw_path, &provenance()).unwrap();
    std::fs::write(&summary_path, artifacts::summary_bytes(&summary).unwrap()).unwrap();
    std::fs::remove_file(&raw_path).unwrap();
    let actual = bench::compare_against_path(&current, &summary_path).unwrap();
    let mut expected = serde_json::to_value(expected).unwrap();
    expected["path"] = json!(summary_path);
    assert_eq!(serde_json::to_value(actual).unwrap(), expected);
    let mut invalid = serde_json::to_value(summary).unwrap();
    invalid["summary_version"] = json!(999);
    std::fs::write(&summary_path, serde_json::to_vec(&invalid).unwrap()).unwrap();
    assert!(bench::compare_against_path(&current, &summary_path)
        .unwrap_err()
        .contains("summary version"));
    std::fs::write(&summary_path, b"{}").unwrap();
    assert!(bench::compare_against_path(&current, &summary_path).is_err());
}

fn assert_offline_reference_parity(
    current: &bench::Report,
    raw_path: &Path,
    summary_path: &Path,
) -> bool {
    let expected = bench::compare_against_path(current, raw_path);
    let actual = bench::compare_against_path(current, summary_path);
    match (expected, actual) {
        (Ok(expected), Ok(actual)) => {
            let mut expected = serde_json::to_value(expected).unwrap();
            let mut actual = serde_json::to_value(actual).unwrap();
            actual["path"] = expected["path"].clone();
            keep_readings_both_sides_define(&mut expected, &mut actual, summary_path);
            assert_eq!(actual, expected, "reference {}", raw_path.display());
            true
        }
        (Err(expected), Err(actual)) => {
            assert_eq!(
                actual.replace(summary_path.to_str().unwrap(), raw_path.to_str().unwrap()),
                expected
            );
            false
        }
        (expected, actual) => panic!(
            "full/summary behavior differs for {}: {expected:?} / {actual:?}",
            raw_path.display()
        ),
    }
}

/// A stored summary keeps the case readings its converter defined, while a
/// full report is re-derived by the current reader, which also yields readings
/// added later from data the report already held (T14.F12 `*_per_mutated_births`).
/// Per-case parity therefore covers only readings named in the summary's
/// stored `comparison_inputs`; the summary side of each skipped reading must
/// be unmeasured, and every compared case must keep at least one reading.
fn keep_readings_both_sides_define(expected: &mut Value, actual: &mut Value, summary_path: &Path) {
    let summary: Value = serde_json::from_slice(&std::fs::read(summary_path).unwrap()).unwrap();
    let stored = &summary["comparison_inputs"]["case_readings"];
    let Some(cases) = actual.get_mut("cases").and_then(Value::as_array_mut) else {
        return;
    };
    for case in cases {
        let name = case["case"].as_str().unwrap().to_string();
        let Some(rows) = stored.get(&name).and_then(Value::as_array) else {
            continue;
        };
        let defined: Vec<&Value> = rows.iter().map(|row| &row[0]).collect();
        let readings = case["readings"].as_array_mut().unwrap();
        for skipped in readings.iter().filter(|r| !defined.contains(&&r["name"])) {
            assert!(skipped["reference"].is_null(), "{name}: {skipped}");
            assert!(skipped["percent_delta"].is_null(), "{name}: {skipped}");
        }
        readings.retain(|reading| defined.contains(&&reading["name"]));
        assert!(!readings.is_empty(), "{name}: no shared readings");
        let expected_case = expected["cases"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|other| other["case"] == name.as_str())
            .unwrap();
        expected_case["readings"]
            .as_array_mut()
            .unwrap()
            .retain(|reading| defined.contains(&&reading["name"]));
    }
}

#[test]
fn offline_pair_parity_preserves_compatible_incompatible_and_absent_references() {
    let dir = Temp::new();
    let raw_path = dir.0.join("raw.json");
    let summary_path = dir.0.join("summary.json");
    let raw = synthetic_full_report();
    std::fs::write(&raw_path, &raw).unwrap();
    artifacts::convert(&raw_path, &summary_path, &provenance()).unwrap();
    let mut current: bench::Report = serde_json::from_slice(&raw).unwrap();

    assert!(assert_offline_reference_parity(
        &current,
        &raw_path,
        &summary_path
    ));
    current.deterministic.profile.ticks += 1;
    assert!(!assert_offline_reference_parity(
        &current,
        &raw_path,
        &summary_path
    ));
    assert!(!assert_offline_reference_parity(
        &current,
        &dir.0.join("absent-full.json"),
        &dir.0.join("absent-summary.json")
    ));
}

/// A world pair whose stored summary predates `reading`: the summary's
/// `comparison_inputs` lack it while the full report still derives it.
fn world_pair_without_stored_reading(
    dir: &Temp,
    reading: &str,
) -> (bench::Report, PathBuf, PathBuf) {
    let raw_path = dir.0.join("raw.json");
    let summary_path = dir.0.join("summary.json");
    let raw = serde_json::to_vec(&world_source()).unwrap();
    std::fs::write(&raw_path, &raw).unwrap();
    artifacts::convert(&raw_path, &summary_path, &provenance()).unwrap();
    let mut summary: Value =
        serde_json::from_slice(&std::fs::read(&summary_path).unwrap()).unwrap();
    let stored = summary["comparison_inputs"]["case_readings"]["test world"]
        .as_array_mut()
        .unwrap();
    let before = stored.len();
    stored.retain(|row| row[0] != reading);
    assert_eq!(
        stored.len() + 1,
        before,
        "{reading} must be stored before removal"
    );
    std::fs::write(&summary_path, serde_json::to_vec(&summary).unwrap()).unwrap();
    (
        serde_json::from_slice(&raw).unwrap(),
        raw_path,
        summary_path,
    )
}

#[test]
fn offline_pair_parity_skips_readings_the_stored_summary_predates() {
    let dir = Temp::new();
    let (current, raw_path, summary_path) =
        world_pair_without_stored_reading(&dir, "pass_cap_hits_per_creature_tick");
    assert!(assert_offline_reference_parity(
        &current,
        &raw_path,
        &summary_path
    ));
}

#[test]
#[should_panic(expected = "reference")]
fn offline_pair_parity_still_fails_on_a_reading_both_sides_define() {
    let dir = Temp::new();
    let (current, raw_path, summary_path) =
        world_pair_without_stored_reading(&dir, "pass_cap_hits_per_creature_tick");
    let mut summary: Value =
        serde_json::from_slice(&std::fs::read(&summary_path).unwrap()).unwrap();
    let stored = summary["comparison_inputs"]["case_readings"]["test world"]
        .as_array_mut()
        .unwrap();
    let births = stored
        .iter_mut()
        .find(|row| row[0] == "births_per_creature_tick")
        .unwrap();
    births[1] = json!("12345");
    std::fs::write(&summary_path, serde_json::to_vec(&summary).unwrap()).unwrap();
    assert_offline_reference_parity(&current, &raw_path, &summary_path);
}

/// Explicitly opt in with the saved migration manifest; only stored bytes and
/// the existing comparison API are exercised. No simulation or assay runs.
#[test]
#[ignore = "requires PETRI_HISTORICAL_MANIFEST pointing to the preserved T15.F02 corpus"]
fn historical_corpus_preserves_claims_identity_and_all_reference_comparisons() {
    let manifest_path = std::env::var_os("PETRI_HISTORICAL_MANIFEST")
        .expect("PETRI_HISTORICAL_MANIFEST must name the preserved manifest");
    let manifest: Value = serde_json::from_slice(&std::fs::read(manifest_path).unwrap()).unwrap();
    let blobs = manifest["blobs"].as_array().unwrap();
    let pairs: Vec<_> = manifest["reports"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|report| {
            let selected = report["selected_blob"].as_str()?;
            let blob = blobs
                .iter()
                .find(|blob| blob["git_blob"] == selected)
                .unwrap();
            Some((
                PathBuf::from(blob["raw"]["path"].as_str().unwrap()),
                PathBuf::from(report["summary"]["path"].as_str().unwrap()),
            ))
        })
        .collect();
    assert!(!pairs.is_empty(), "the selected corpus must not be empty");
    let mut compatible = 0;
    let mut incompatible = 0;
    for (raw_path, summary_path) in &pairs {
        let raw = std::fs::read(raw_path).unwrap();
        let source: Value = serde_json::from_slice(&raw).unwrap();
        let current: bench::Report = serde_json::from_slice(&raw).unwrap();
        let summary: Value = serde_json::from_slice(&std::fs::read(summary_path).unwrap()).unwrap();
        assert_eq!(summary["raw"]["sha256"], artifacts::sha256(&raw));
        assert_eq!(summary["raw"]["bytes"], raw.len());
        assert_eq!(summary["feature"], source["feature"]);
        assert_eq!(summary["comparison"], source["comparison"]);
        for field in ["profile", "per_seed", "per_creature_tick"] {
            assert_eq!(
                summary["deterministic"][field],
                source["deterministic"][field]
            );
        }
        // Summary v2 drops totals; the omission is declared, not silent.
        if source["deterministic"].get("totals").is_some() {
            assert!(summary["deterministic"].get("totals").is_none());
            assert!(summary["omitted_details"]
                .as_array()
                .unwrap()
                .contains(&json!("deterministic.totals")));
        }
        for field in ["git_revision", "generated_at", "host", "threads"] {
            assert_eq!(summary["environment"][field], source["environment"][field]);
        }
        for claim in summary["claims"].as_array().unwrap() {
            assert_eq!(
                source.pointer(claim["pointer"].as_str().unwrap()).unwrap(),
                &claim["value"]
            );
        }
        if let Some(evidence) = source.get("measurement_evidence") {
            assert_eq!(&summary["measurement_evidence"], evidence);
        } else {
            assert!(summary["measurement_evidence"]
                .as_object()
                .unwrap()
                .values()
                .all(Value::is_null));
        }
        for (reference_raw, reference_summary) in &pairs {
            if assert_offline_reference_parity(&current, reference_raw, reference_summary) {
                compatible += 1;
            } else {
                incompatible += 1;
            }
        }
    }
    println!(
        "historical corpus parity: {} selected reports, {compatible} compatible pairs, {incompatible} incompatible pairs",
        pairs.len()
    );
}

#[test]
fn summary_rejects_inconsistent_measured_metadata() {
    let dir = Temp::new();
    let path = dir.0.join("raw.json");
    let raw = synthetic_full_report();
    std::fs::write(&path, &raw).unwrap();
    let report: bench::Report = serde_json::from_slice(&raw).unwrap();
    let original =
        serde_json::to_value(artifacts::summarize(&raw, &path, &provenance()).unwrap()).unwrap();
    let summary_path = dir.0.join("summary.json");
    for (pointer, replacement) in [
        ("/source_schema_version", json!(999)),
        ("/feature", json!("wrong feature")),
        ("/environment/git_revision", json!("wrong revision")),
        ("/environment/generated_at", json!("wrong time")),
        ("/environment/host/hostname", json!("wrong host")),
        ("/environment/wall_clock_ms_per_creature_tick", json!(123.0)),
        (
            "/deterministic/per_creature_tick/vm_steps",
            json!("999.000000"),
        ),
        (
            "/comparison_inputs/per_creature_tick/vm_steps",
            json!("not a reading"),
        ),
    ] {
        let mut invalid = original.clone();
        *invalid.pointer_mut(pointer).unwrap() = replacement;
        std::fs::write(&summary_path, serde_json::to_vec(&invalid).unwrap()).unwrap();
        assert!(
            bench::compare_against_path(&report, &summary_path).is_err(),
            "accepted inconsistent {pointer}"
        );
    }

    let mut invalid_reading = original;
    invalid_reading["comparison_inputs"]["case_readings"]["undeclared"] =
        json!([["reading", "not a number"]]);
    std::fs::write(&summary_path, serde_json::to_vec(&invalid_reading).unwrap()).unwrap();
    assert!(
        bench::compare_against_path(&report, &summary_path)
            .unwrap_err()
            .contains("invalid lossless comparison reading"),
        "every stored comparison reading is validated, including undeclared case keys"
    );
}

#[test]
fn raw_verification_rejects_changed_shorter_and_longer_files() {
    let dir = Temp::new();
    let path = dir.0.join("raw.json");
    let raw = synthetic_full_report();
    let mut changed = raw.clone();
    changed[0] = b' ';
    let mut longer = raw.clone();
    longer.push(b'\n');
    for stored in [&changed[..], &raw[..raw.len() - 1], &longer[..]] {
        std::fs::write(&path, stored).unwrap();
        assert!(artifacts::summarize(&raw, &path, &provenance())
            .unwrap_err()
            .contains("raw bytes differ"));
    }
}

#[test]
fn hardlink_aliases_are_rejected_before_any_file_is_truncated() {
    let dir = Temp::new();
    let raw_path = dir.0.join("raw.json");
    let alias_path = dir.0.join("alias.json");
    let raw = synthetic_full_report();
    std::fs::write(&raw_path, &raw).unwrap();
    std::fs::hard_link(&raw_path, &alias_path).unwrap();
    assert!(artifacts::convert(&raw_path, &alias_path, &provenance()).is_err());
    assert_eq!(std::fs::read(&raw_path).unwrap(), raw);
    let pair = sweep(
        &dir.0,
        &["--out", "raw.json", "--summary-out", "alias.json"],
    );
    assert!(!pair.status.success());
    assert!(String::from_utf8_lossy(&pair.stderr).contains("distinct"));
    assert_eq!(std::fs::read(&raw_path).unwrap(), raw);
    let reference = sweep(
        &dir.0,
        &[
            "--out",
            "raw.json",
            "--summary-out",
            "summary.json",
            "--compare",
            "alias.json",
        ],
    );
    assert!(!reference.status.success());
    assert!(String::from_utf8_lossy(&reference.stderr).contains("overwrite comparison reference"));
    assert_eq!(std::fs::read(&raw_path).unwrap(), raw);
    assert!(!dir.0.join("summary.json").exists());
}

#[cfg(unix)]
#[test]
fn self_reference_resolution_errors_are_not_ignored() {
    use std::os::unix::fs::PermissionsExt;

    let dir = Temp::new();
    let raw_path = dir.0.join("raw.json");
    std::fs::write(&raw_path, synthetic_full_report()).unwrap();
    let loop_path = dir.0.join("loop");
    std::os::unix::fs::symlink(&loop_path, &loop_path).unwrap();
    let mut report: bench::Report = serde_json::from_slice(&synthetic_full_report()).unwrap();
    let selection = bench::ReferenceSelection {
        paths: vec![raw_path],
        absence: None,
    };
    assert!(
        bench::apply_comparisons_for_outputs(&mut report, &selection, &[&loop_path])
            .unwrap_err()
            .contains("cannot resolve")
    );

    let blocked = dir.0.join("blocked");
    std::fs::create_dir(&blocked).unwrap();
    std::fs::set_permissions(&blocked, std::fs::Permissions::from_mode(0o000)).unwrap();
    let blocked_result = artifacts::resolved_path(&blocked.join("child"));
    std::fs::set_permissions(&blocked, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(
        blocked_result.unwrap_err().contains("cannot resolve"),
        "non-NotFound resolution errors must not be treated as absent paths"
    );
}

#[test]
fn measurement_evidence_distinguishes_clean_and_dirty_git_worktrees() {
    let dir = Temp::new();
    let run_git = |args: &[&str]| {
        let output = Command::new("git")
            .current_dir(&dir.0)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    };
    run_git(&["init", "--quiet"]);
    std::fs::write(dir.0.join("tracked"), b"clean").unwrap();
    run_git(&["add", "tracked"]);
    run_git(&[
        "-c",
        "user.name=Test",
        "-c",
        "user.email=test@example.invalid",
        "-c",
        "core.hooksPath=/dev/null",
        "commit",
        "--quiet",
        "-m",
        "fixture",
    ]);
    let invocation = artifacts::Invocation {
        executable: "v3-cli".into(),
        arguments: Vec::new(),
        working_directory: dir.0.clone(),
    };

    assert_eq!(
        artifacts::measurement_evidence(&invocation, false)["dirty"],
        false
    );
    std::fs::write(dir.0.join("untracked"), b"dirty").unwrap();
    assert_eq!(
        artifacts::measurement_evidence(&invocation, false)["dirty"],
        true
    );
}

fn sweep(dir: &Path, extra: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_v3-cli"))
        .args(TELEMETRY_OFF)
        .current_dir(dir)
        .args([
            "bench",
            "--profile",
            "sweep",
            "--width",
            "8",
            "--height",
            "8",
            "--founders",
            "2",
            "--seeds",
            "11",
            "--ticks",
            "1",
            "--threads",
            "1",
        ])
        .args(extra)
        .output()
        .unwrap()
}

#[test]
fn direct_sweep_writes_pair_and_conversion_never_overwrites_input() {
    let dir = Temp::new();
    let run = sweep(&dir.0, &["--out", "raw.json"]);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let raw = std::fs::read(dir.0.join("raw.json")).unwrap();
    let summary: Value =
        serde_json::from_slice(&std::fs::read(dir.0.join("raw.summary.json")).unwrap()).unwrap();
    assert_eq!(summary["raw"]["sha256"], artifacts::sha256(&raw));
    assert_eq!(summary["measurement_evidence"]["cli_exit"]["code"], 0);
    assert!(summary["measurement_evidence"]["outer_exit"].is_null());
    assert!(summary["measurement_evidence"]["effective_config_digest"].is_string());
    let invocation = &summary["measurement_evidence"]["command"];
    assert_eq!(invocation["working_directory"], ".");
    assert_eq!(invocation["executable"], "<external>/v3-cli");
    assert_eq!(summary["conversion"]["converter"], *invocation);
    assert_eq!(summary["raw"]["path"], "raw.json");
    assert_records_no_machine_paths(&summary, &dir.0);
    assert!(invocation["arguments"]
        .as_array()
        .unwrap()
        .contains(&json!("--out")));
    std::fs::write(
        dir.0.join("provenance.json"),
        serde_json::to_vec(&provenance()).unwrap(),
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_v3-cli"))
        .args(TELEMETRY_OFF)
        .current_dir(&dir.0)
        .args([
            "bench-summarize",
            "--input",
            "raw.json",
            "--out",
            "raw.json",
            "--provenance",
            "provenance.json",
        ])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert_eq!(std::fs::read(dir.0.join("raw.json")).unwrap(), raw);
}

#[test]
fn write_failure_and_aliases_fail_before_announcing_pair() {
    let dir = Temp::new();
    std::fs::write(dir.0.join("blocked"), b"not a directory").unwrap();
    let failed = sweep(
        &dir.0,
        &["--out", "blocked/raw.json", "--summary-out", "summary.json"],
    );
    assert!(!failed.status.success());
    assert!(!dir.0.join("summary.json").exists());
    assert!(!String::from_utf8_lossy(&failed.stdout).contains("wrote"));
    std::fs::create_dir(dir.0.join("summary directory")).unwrap();
    let failed_summary = sweep(
        &dir.0,
        &[
            "--out",
            "complete-raw.json",
            "--summary-out",
            "summary directory",
        ],
    );
    assert!(!failed_summary.status.success());
    assert!(dir.0.join("complete-raw.json").is_file());
    assert!(!String::from_utf8_lossy(&failed_summary.stdout).contains("wrote"));
    let aliased = sweep(
        &dir.0,
        &["--out", "raw.json", "--summary-out", "./raw.json"],
    );
    assert!(!aliased.status.success());
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&dir.0, dir.0.join("alias")).unwrap();
        let aliased = sweep(
            &dir.0,
            &["--out", "raw.json", "--summary-out", "alias/raw.json"],
        );
        assert!(!aliased.status.success());
    }
}

proptest! {
    #[test]
    fn persistence_and_claims_have_fixed_bounds(sample_count in 0usize..100) {
        let dir = Temp::new();
        let path = dir.0.join("raw.json");
        let mut source = world_source();
        let row = &mut source["deterministic"]["goal_indicators"]["population_persistence"]["per_seed"][0];
        let sample = row["samples"][0].clone();
        row["samples"] = json!((0..sample_count).map(|i| {
            let mut sample = sample.clone(); sample["tick"] = json!(i); sample
        }).collect::<Vec<_>>());
        let raw = serde_json::to_vec(&source).unwrap();
        std::fs::write(&path, &raw).unwrap();
        let summary = artifacts::summarize(&raw, &path, &provenance()).unwrap();
        let samples = summary.deterministic["goal_indicators"]["population_persistence"]["per_seed"][0]["samples"].as_array().unwrap();
        prop_assert_eq!(samples.len(), sample_count.min(artifacts::MAX_PERSISTENCE_CHECKPOINTS));
        if sample_count > 0 {
            prop_assert_eq!(&samples[0]["tick"], &json!(0));
            prop_assert_eq!(&samples.last().unwrap()["tick"], &json!(sample_count - 1));
        }
        prop_assert!(summary.claims.len() <= artifacts::MAX_CLAIMS);
        for claim in summary.claims {
            prop_assert_eq!(source.pointer(&claim.pointer), Some(&claim.value));
        }
    }

    #[test]
    fn comparison_inputs_keep_unrounded_case_ratios(numerator in 0u64..100000, denominator in 1u64..100000) {
        let dir = Temp::new();
        let path = dir.0.join("raw.json");
        let mut source = world_source();
        source["deterministic"]["per_seed"][0]["births"] = json!(numerator);
        source["deterministic"]["per_seed"][0]["creature_ticks"] = json!(denominator);
        let raw = serde_json::to_vec(&source).unwrap();
        std::fs::write(&path, &raw).unwrap();
        let summary = artifacts::summarize(&raw, &path, &provenance()).unwrap();
        let summary_path = dir.0.join("summary.json");
        std::fs::write(&summary_path, artifacts::summary_bytes(&summary).unwrap()).unwrap();
        let mut current: bench::Report = serde_json::from_slice(&raw).unwrap();
        current.deterministic.per_seed[0].births += 1;
        let mut full = serde_json::to_value(bench::compare_against_path(&current, &path).unwrap()).unwrap();
        full["path"] = json!(summary_path);
        let compact = serde_json::to_value(bench::compare_against_path(&current, &summary_path).unwrap()).unwrap();
        prop_assert_eq!(compact, full);
    }
}

#[test]
fn both_output_identities_are_excluded_and_explicit_raw_cannot_overwrite_reference() {
    let dir = Temp::new();
    let raw_path = dir.0.join("raw.json");
    let summary_path = dir.0.join("summary.json");
    let mut report: bench::Report = serde_json::from_slice(&synthetic_full_report()).unwrap();
    let selection = bench::ReferenceSelection {
        paths: vec![raw_path.clone(), summary_path.clone()],
        absence: None,
    };
    assert!(!bench::apply_comparisons_for_outputs(
        &mut report,
        &selection,
        &[&raw_path, &summary_path]
    )
    .unwrap());
    assert!(report.comparison.references.is_empty());
    assert!(report
        .comparison
        .reference_absence
        .unwrap()
        .contains("own output path"));
    std::fs::write(&raw_path, b"untouched reference").unwrap();
    let failed = sweep(
        &dir.0,
        &[
            "--out",
            "raw.json",
            "--summary-out",
            "summary.json",
            "--compare",
            "./raw.json",
        ],
    );
    assert!(!failed.status.success());
    assert!(String::from_utf8_lossy(&failed.stderr).contains("overwrite comparison reference"));
    assert_eq!(std::fs::read(&raw_path).unwrap(), b"untouched reference");
    assert!(!summary_path.exists());
}

#[test]
fn summary_profile_errors_case_labels_and_host_rules_match_full() {
    let dir = Temp::new();
    let raw_path = dir.0.join("raw.json");
    let summary_path = dir.0.join("summary.json");
    let mut source = world_source();
    source["environment"]["host"]["hostname"] = json!("different host");
    let raw = serde_json::to_vec(&source).unwrap();
    std::fs::write(&raw_path, &raw).unwrap();
    let summary = artifacts::summarize(&raw, &raw_path, &provenance()).unwrap();
    std::fs::write(&summary_path, artifacts::summary_bytes(&summary).unwrap()).unwrap();
    let mut current: bench::Report = serde_json::from_value(world_source()).unwrap();
    current.deterministic.profile.cases[0].config_digest = "changed".into();
    current.deterministic.profile.cases.push(bench::GoalCase {
        name: "absent world".into(),
        ..current.deterministic.profile.cases[0].clone()
    });
    let compact = bench::compare_against_path(&current, &summary_path).unwrap();
    assert!(compact.wall_clock.is_none());
    assert!(compact.cases[0].inputs_changed);
    assert!(compact.cases[1].absent_in_reference);
    let extinction = compact.cases[0]
        .readings
        .iter()
        .find(|r| r.name == "extinction_tick")
        .unwrap();
    assert!(extinction.percent_delta.is_none());
    let mut full =
        serde_json::to_value(bench::compare_against_path(&current, &raw_path).unwrap()).unwrap();
    full["path"] = json!(summary_path);
    assert_eq!(serde_json::to_value(compact).unwrap(), full);
    current.deterministic.profile.ticks += 1;
    assert!(bench::compare_against_path(&current, &summary_path)
        .unwrap_err()
        .contains("different profile"));
    assert!(
        bench::compare_against_path(&current, &dir.0.join("missing.json"))
            .unwrap_err()
            .contains("failed to read reference")
    );
}

#[test]
fn severe_completed_sweep_retains_both_artifacts_and_status() {
    let dir = Temp::new();
    assert!(sweep(&dir.0, &["--out", "reference.json"]).status.success());
    let mut reference: Value =
        serde_json::from_slice(&std::fs::read(dir.0.join("reference.json")).unwrap()).unwrap();
    reference["deterministic"]["per_creature_tick"]["mesh_hops"] = json!("0.000000");
    std::fs::write(
        dir.0.join("reference.json"),
        serde_json::to_vec(&reference).unwrap(),
    )
    .unwrap();
    let result = sweep(
        &dir.0,
        &["--out", "severe.json", "--compare", "reference.json"],
    );
    assert_eq!(result.status.code(), Some(3));
    let summary: Value =
        serde_json::from_slice(&std::fs::read(dir.0.join("severe.summary.json")).unwrap()).unwrap();
    assert_eq!(summary["comparison"]["severe"], true);
    assert_eq!(summary["measurement_evidence"]["cli_exit"]["code"], 3);
    assert_eq!(
        summary["raw"]["sha256"],
        artifacts::sha256(&std::fs::read(dir.0.join("severe.json")).unwrap())
    );
}

#[test]
fn output_defaults_resolve_main_and_linked_checkouts_with_spaces() {
    let dir = Temp::new();
    let main = dir.0.join("main checkout");
    let linked = dir.0.join("linked checkout");
    std::fs::create_dir(&main).unwrap();
    let git = |cwd: &Path, args: &[&str]| {
        let output = Command::new("git")
            .current_dir(cwd)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    };
    git(&main, &["init", "--quiet"]);
    git(
        &main,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "core.hooksPath=/dev/null",
            "commit",
            "--quiet",
            "--allow-empty",
            "-m",
            "fixture",
        ],
    );
    git(
        &main,
        &[
            "worktree",
            "add",
            "--quiet",
            "--detach",
            linked.to_str().unwrap(),
        ],
    );
    for checkout in [&main, &linked] {
        for profile in ["gate", "goal", "sweep"] {
            let paths =
                artifacts::output_paths(checkout, profile, Some("test-feature"), None, None)
                    .unwrap();
            assert_eq!(
                paths.raw,
                main.canonicalize()
                    .unwrap()
                    .join(format!(".bench-artifacts/test-feature/{profile}.json"))
            );
            let suffix = if profile == "gate" {
                String::new()
            } else {
                format!("-{profile}")
            };
            assert_eq!(
                paths.summary,
                checkout
                    .canonicalize()
                    .unwrap()
                    .join(format!("docs/progress/features/test-feature{suffix}.json"))
            );
        }
        let result = sweep(checkout, &["--feature", "test-feature"]);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert!(main
            .join(".bench-artifacts/test-feature/sweep.json")
            .is_file());
        let summary: Value = serde_json::from_slice(
            &std::fs::read(checkout.join("docs/progress/features/test-feature-sweep.json"))
                .unwrap(),
        )
        .unwrap();
        // Paths are relative to the main checkout, which holds the raw artifact.
        assert_eq!(
            summary["raw"]["path"],
            ".bench-artifacts/test-feature/sweep.json"
        );
        let working_directory = if checkout == &main {
            "."
        } else {
            "<external>/linked checkout"
        };
        assert_eq!(
            summary["measurement_evidence"]["command"]["working_directory"],
            working_directory
        );
        assert_records_no_machine_paths(&summary, &dir.0);
    }
    let overrides = artifacts::output_paths(
        &dir.0,
        "gate",
        Some("test-feature"),
        Some(Path::new("custom raw.json")),
        Some(Path::new("custom summary.json")),
    )
    .unwrap();
    assert_eq!(
        overrides.raw,
        dir.0.canonicalize().unwrap().join("custom raw.json")
    );
    assert!(artifacts::output_paths(&dir.0, "gate", Some("test-feature"), None, None).is_err());
    assert!(artifacts::output_paths(&main, "sweep", Some("../escape"), None, None).is_err());
    let bare = dir.0.join("bare repository");
    git(
        &dir.0,
        &[
            "clone",
            "--quiet",
            "--bare",
            main.to_str().unwrap(),
            bare.to_str().unwrap(),
        ],
    );
    let bare_linked = dir.0.join("bare linked checkout");
    git(
        &bare,
        &[
            "worktree",
            "add",
            "--quiet",
            "--detach",
            bare_linked.to_str().unwrap(),
        ],
    );
    assert!(
        artifacts::output_paths(&bare_linked, "gate", Some("test-feature"), None, None).is_err()
    );
    assert!(artifacts::output_paths(
        &bare_linked,
        "gate",
        Some("test-feature"),
        Some(Path::new("raw.json")),
        Some(Path::new("summary.json"))
    )
    .is_ok());
}

/// Integer-keyed maps serialize with string keys; the goal reader must parse
/// them back inside `Indicator::Defined`, which the buffered
/// `#[serde(untagged)]` derive could not.
#[test]
fn goal_reader_reads_back_integer_keyed_maps_inside_a_defined_indicator() {
    #[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
    struct Reading {
        retained_at: std::collections::BTreeMap<u32, u64>,
    }
    let written = bench::Indicator::Defined(Reading {
        retained_at: [(16, 2), (64, 1)].into(),
    });
    let text = serde_json::to_string(&written).unwrap();
    let read: bench::Indicator<Reading> = serde_json::from_str(&text).unwrap();
    assert_eq!(read, written);
}

#[test]
fn goal_reader_keeps_bare_strings_undefined() {
    let indicator: bench::Indicator<bench::DriftDepth> =
        serde_json::from_str("\"Undefined\"").unwrap();
    assert_eq!(indicator, bench::Indicator::Undefined("Undefined".into()));
}

/// A world's `mutation_effects` block (T11.F26) rides the v1 stage whole; v2
/// keeps what the progress page reads and names the rest in
/// `omitted_details`. A source without it projects none.
#[test]
fn world_mutation_effects_keeps_page_reads() {
    use v3_core::neighborhood::mutation_effects as effects;
    let mut config = v3_core::config::SimulationConfig::default();
    config.world.width = 16;
    config.world.height = 16;
    config.population.initial_creatures = 3;
    let sim = v3_core::simulation::seed_simulation(config.clone(), 3);
    let battery = v3_core::neighborhood::Battery::generate(config.world.food.types.len());
    let founder = v3_core::creature::founder::founder_genome(
        v3_core::config::FounderProfile::V3Alpha1,
        v3_core::creature::founder::default_founder_body(),
    );
    let context = v3_core::neighborhood::EvalContext::from_config(&config);
    let sizes = effects::Sizes {
        parents: 1,
        proposals: 2,
        pairs_per_parent: 1,
        recorded_contexts: 2,
    };
    let reading = effects::observe(
        effects::WorldInputs {
            founder: &founder,
            drift: &[],
            selected: Err("extinct: no living creature at the terminal tick"),
            sim: &sim,
            world_seed: 3,
        },
        &battery,
        &config.mutation,
        &context,
        sizes,
    );
    let block = serde_json::to_value(bench::mutation_effects::project(
        &reading,
        &bench::mutation_effects::ExposureInputs {
            drift: &[],
            read: None,
        },
        sizes,
    ))
    .unwrap();

    let dir = Temp::new();
    let path = dir.0.join("raw.json");
    let mut source = world_source();
    source["deterministic"]["goal_indicators"]["cases"][0]["mutation_effects"] = block.clone();
    let raw = serde_json::to_vec(&source).unwrap();
    std::fs::write(&path, &raw).unwrap();
    let v1 = artifacts::summarize_v1(&raw, &path, &provenance()).unwrap();
    assert_eq!(
        v1.deterministic["goal_indicators"]["cases"][0]["mutation_effects"],
        block
    );
    let summary = artifacts::summarize(&raw, &path, &provenance()).unwrap();
    let kept = &summary.deterministic["goal_indicators"]["cases"][0]["mutation_effects"];
    for key in ["version", "battery_version", "count_fields"] {
        assert_eq!(kept[key], block[key], "{key}");
    }
    assert!(kept.get("proposal_rule").is_none());
    assert_eq!(
        kept["exposure"][0]["births_total"],
        block["exposure"][0]["births_total"]
    );
    assert_eq!(
        kept["exposure"][0]["from_acting"],
        block["exposure"][0]["from_acting"]
    );
    assert!(kept["exposure"][0].get("from_actionless").is_none());
    assert_eq!(kept["coverage"]["recorded"], block["coverage"]["recorded"]);
    assert!(kept["coverage"].get("pair_rule").is_none());
    let founder = &kept["cohorts"][0];
    assert_eq!(founder["totals"], block["cohorts"][0]["totals"]);
    assert_eq!(founder["operators"], block["cohorts"][0]["operators"]);
    // T29.F03: the founder is 87 units, 80 brain and 7 body (T29.F02: 85;
    // T25.F02: 80; 97 before it).
    assert_eq!(
        founder["parents"],
        json!([{"depth_or_generation": 0, "genome_size": 87}])
    );
    assert!(founder["coverage"].get("parents_evaluated").is_none());
    // An Undefined cohort stays its reason string.
    assert_eq!(kept["cohorts"][2], block["cohorts"][2]);
    assert!(kept["cohorts"][2].is_string());
    assert!(
        summary
            .omitted_details
            .iter()
            .any(|path| path
                == "deterministic.goal_indicators.cases[].mutation_effects.proposal_rule")
    );

    let historical = serde_json::to_vec(&world_source()).unwrap();
    std::fs::write(&path, &historical).unwrap();
    let summary = artifacts::summarize(&historical, &path, &provenance()).unwrap();
    assert!(summary.deterministic["goal_indicators"]["cases"][0]
        .get("mutation_effects")
        .is_none());
}

/// A world's `action_attempts` block (T16.F02) is kept whole by both summary
/// projections, and a source without it projects none, never zeros.
#[test]
fn world_action_attempts_block_is_kept_whole_and_absent_when_unmeasured() {
    let block = json!({
        "eat_attempted_total": 10,
        "eat_failed_total": 4,
        "reproduce_attempted_total": 7,
        "reproduce_rejected_by_reason": {
            "RejectedAgeConstraints": 1,
            "RejectedEnergyConstraints": 3,
            "RejectedInvalidTarget": 2,
            "RejectedPopulationCap": 0,
        },
        "reproduce_rejected_litter_total": 2,
    });
    let dir = Temp::new();
    let path = dir.0.join("raw.json");
    let mut source = world_source();
    source["deterministic"]["goal_indicators"]["cases"][0]["action_attempts"] = block.clone();
    let raw = serde_json::to_vec(&source).unwrap();
    std::fs::write(&path, &raw).unwrap();

    let v1 = artifacts::summarize_v1(&raw, &path, &provenance()).unwrap();
    let summary = artifacts::summarize(&raw, &path, &provenance()).unwrap();

    assert_eq!(
        v1.deterministic["goal_indicators"]["cases"][0]["action_attempts"],
        block
    );
    assert_eq!(
        summary.deterministic["goal_indicators"]["cases"][0]["action_attempts"],
        block
    );
    let historical = serde_json::to_vec(&world_source()).unwrap();
    std::fs::write(&path, &historical).unwrap();
    let summary = artifacts::summarize(&historical, &path, &provenance()).unwrap();
    assert!(summary.deterministic["goal_indicators"]["cases"][0]
        .get("action_attempts")
        .is_none());
}

/// A world's `neighborhood_read` block (T14.F12) keeps its rates, its birth
/// counts and the count of its genome rows, and a source without it projects
/// none rather than an empty or zero block.
#[test]
fn world_neighborhood_read_keeps_rates_births_and_genome_count() {
    let dir = Temp::new();
    let path = dir.0.join("raw.json");
    let mut source = world_source();
    let read = neighborhood_read_block();
    source["deterministic"]["goal_indicators"]["cases"][0]["neighborhood_read"] = read.clone();
    let raw = serde_json::to_vec(&source).unwrap();
    std::fs::write(&path, &raw).unwrap();
    let summary = artifacts::summarize(&raw, &path, &provenance()).unwrap();
    assert_eq!(
        summary.deterministic["goal_indicators"]["cases"][0]["neighborhood_read"],
        json!({
            "births": {"births_total": 6, "any_events": read["births"]["any_events"]},
            "silent_per_all_births": "0.000000", "changed_per_all_births": "0.166667",
            "dead_per_all_births": "0.000000", "genome_count": 2
        })
    );

    let historical = serde_json::to_vec(&world_source()).unwrap();
    std::fs::write(&path, &historical).unwrap();
    let summary = artifacts::summarize(&historical, &path, &provenance()).unwrap();
    assert!(summary.deterministic["goal_indicators"]["cases"][0]
        .get("neighborhood_read")
        .is_none());
}

/// A v1 summary as the committed files store it: pretty-printed with a
/// trailing newline, produced by the unchanged full-report-to-v1 stage.
fn write_v1_summary(raw: &[u8], raw_path: &Path, v1_path: &Path) -> Vec<u8> {
    let v1 = artifacts::summarize_v1(raw, raw_path, &provenance()).unwrap();
    assert_eq!(v1.summary_version, 1);
    let mut bytes = serde_json::to_vec_pretty(&v1).unwrap();
    bytes.push(b'\n');
    std::fs::write(v1_path, &bytes).unwrap();
    bytes
}

/// A world's T14.F12 `neighborhood_read` block, sampling two genomes.
fn neighborhood_read_block() -> Value {
    let tally = json!({
        "trials": 1, "skipped": 0, "applied": 1, "silent": 0, "changed": 1, "dead": 0,
        "changed_only_in_sequences": 0, "silent_fraction": "0.000000",
        "changed_fraction": "1.000000", "dead_fraction": "0.000000",
        "mean_fraction_differing": "0.500000"
    });
    json!({
        "version": "neighborhood-read-v1", "battery_version": "neighborhood-v1",
        "sample_seed_formula": "8000000 + world_seed",
        "birth_seed_formula": "8000000 + 1000 * (sample_index + 1) + 9000 + birth_index",
        "population_size": 5, "sample_size_requested": 2, "sample_size": 2, "birth_trials": 3,
        "births": {"births_total": 6, "by_requested_events": [{"requested_events": 0, "births": 5},
                   {"requested_events": 1, "births": 1}], "zero_event_births": 5,
                   "any_events": tally, "by_events": [{"applied_events": 1, "tally": tally}]},
        "silent_per_all_births": "0.000000", "changed_per_all_births": "0.166667",
        "dead_per_all_births": "0.000000",
        "generation_sum": 7, "mean_generation": "3.500000",
        "genome_size_sum": 222, "mean_genome_size": "111.000000",
        "total_nodes": 20, "mean_total_nodes": "10.000000",
        "reachable_nodes": 14, "mean_reachable_nodes": "7.000000",
        "executed_nodes": 10, "mean_executed_nodes": "5.000000",
        "genomes": [
            {"rank": 0, "creature_id": "CreatureId(1)", "lineage_id": 1, "generation": 3,
             "genome_size": 111, "total_nodes": 10, "reachable_nodes": 7, "executed_nodes": 5,
             "births_total": 3, "zero_event_births": 2, "silent": 0, "changed": 1, "dead": 0},
            {"rank": 4, "creature_id": "CreatureId(9)", "lineage_id": 2, "generation": 4,
             "genome_size": 111, "total_nodes": 10, "reachable_nodes": 7, "executed_nodes": 5,
             "births_total": 3, "zero_event_births": 3, "silent": 0, "changed": 0, "dead": 0}
        ]
    })
}

/// A goal report carrying detail v2 drops: the neighborhood genome rows.
fn detailed_goal_source() -> Value {
    let mut source = world_source();
    source["deterministic"]["goal_indicators"]["cases"][0]["neighborhood_read"] =
        neighborhood_read_block();
    source
}

/// Every `a.b[].c` path present in `v1` but absent from `v2`, walked
/// independently of the production diff.
fn dropped_paths(v1: &Value, v2: &Value, path: &str, out: &mut Vec<String>) {
    match (v1, v2) {
        (Value::Object(v1), Value::Object(v2)) => {
            for (key, value) in v1 {
                let child = format!("{path}.{key}");
                match v2.get(key) {
                    Some(kept) => dropped_paths(value, kept, &child, out),
                    None => out.push(child),
                }
            }
        }
        (Value::Array(v1), Value::Array(v2)) => {
            assert_eq!(v1.len(), v2.len(), "{path} keeps every row");
            for (value, kept) in v1.iter().zip(v2) {
                dropped_paths(value, kept, &format!("{path}[]"), out);
            }
        }
        _ => assert_eq!(v1, v2, "{path} is kept byte-identical"),
    }
}

#[test]
fn v2_from_a_full_report_and_from_its_v1_summary_agree_and_repeat_exactly() {
    let dir = Temp::new();
    let raw_path = dir.0.join("raw.json");
    let v1_path = dir.0.join("v1.json");
    let raw = serde_json::to_vec_pretty(&detailed_goal_source()).unwrap();
    std::fs::write(&raw_path, &raw).unwrap();
    let v1_bytes = write_v1_summary(&raw, &raw_path, &v1_path);

    let mut outputs = Vec::new();
    for name in ["full-a.json", "full-b.json"] {
        artifacts::convert(&raw_path, &dir.0.join(name), &provenance()).unwrap();
        outputs.push(std::fs::read(dir.0.join(name)).unwrap());
    }
    for name in ["v1-a.json", "v1-b.json"] {
        artifacts::convert_summary_v1(&v1_path, &dir.0.join(name)).unwrap();
        outputs.push(std::fs::read(dir.0.join(name)).unwrap());
    }
    assert_eq!(
        outputs[0], outputs[1],
        "the full-report route repeats exactly"
    );
    assert_eq!(outputs[2], outputs[3], "the v1 route repeats exactly");
    for bytes in &outputs {
        assert_eq!(bytes.last(), Some(&b'\n'));
        assert!(!bytes[..bytes.len() - 1].contains(&b'\n'), "compact JSON");
    }

    let from_full: Value = serde_json::from_slice(&outputs[0]).unwrap();
    let mut from_v1: Value = serde_json::from_slice(&outputs[2]).unwrap();
    assert_eq!(from_full["summary_version"], 2);
    assert!(from_full["conversion"].get("from_summary_v1").is_none());
    let source = from_v1["conversion"]
        .as_object_mut()
        .unwrap()
        .remove("from_summary_v1")
        .expect("the v1 route records its input");
    assert_eq!(
        source,
        json!({"path": "v1.json", "sha256": artifacts::sha256(&v1_bytes), "bytes": v1_bytes.len()})
    );
    assert_eq!(from_v1, from_full);

    let v1: Value = serde_json::from_slice(&v1_bytes).unwrap();
    assert_eq!(
        from_full["raw"], v1["raw"],
        "raw still names the full report"
    );
    for key in [
        "environment",
        "comparison",
        "comparison_inputs",
        "claims",
        "measurement_evidence",
    ] {
        assert_eq!(from_full[key], v1[key], "{key}");
    }
    let mut dropped = Vec::new();
    dropped_paths(
        &v1["deterministic"],
        &from_full["deterministic"],
        "deterministic",
        &mut dropped,
    );
    assert!(dropped.contains(&"deterministic.totals".to_string()));
    let read = &from_full["deterministic"]["goal_indicators"]["cases"][0]["neighborhood_read"];
    assert_eq!(read["genome_count"], 2);
    assert!(read.get("genomes").is_none());
}

#[test]
fn v2_omitted_details_names_every_dropped_path_and_keeps_v1_notes() {
    let dir = Temp::new();
    let raw_path = dir.0.join("raw.json");
    let raw = serde_json::to_vec(&detailed_goal_source()).unwrap();
    std::fs::write(&raw_path, &raw).unwrap();
    let mut v1 = artifacts::summarize_v1(&raw, &raw_path, &provenance()).unwrap();
    // Detail stored by committed v1 summaries that the tiny report lacks.
    let case = &mut v1.deterministic["goal_indicators"]["cases"][0];
    case["drift_depth"] = json!({"version": "drift-depth-v4", "readings": [{
        "depth": 2000, "changed_per_all_births": "0.004000",
        "births": {"births_total": 2000, "any_events": {"changed": 8}, "by_events": []},
        "opportunities": {"attempted": 9}, "recruitment": {"rows": [1, 2]}
    }]});
    case["mutation_value_totals_by_operator"] = json!({"VmConstantMutation": 3});
    let v2 = serde_json::to_value(artifacts::project_v2(v1.clone()).unwrap()).unwrap();
    let v1 = serde_json::to_value(v1).unwrap();
    let omitted: Vec<_> = v2["omitted_details"]
        .as_array()
        .unwrap()
        .iter()
        .map(|detail| detail.as_str().unwrap().to_string())
        .collect();
    for note in v1["omitted_details"].as_array().unwrap() {
        assert!(
            omitted.contains(&note.as_str().unwrap().to_string()),
            "{note}"
        );
    }
    let mut dropped = Vec::new();
    dropped_paths(
        &v1["deterministic"],
        &v2["deterministic"],
        "deterministic",
        &mut dropped,
    );
    for top in v1.as_object().unwrap().keys() {
        if v2.get(top).is_none() {
            dropped.push(top.clone());
        }
    }
    assert!(!dropped.is_empty());
    for path in &dropped {
        assert!(omitted.contains(path), "{path} dropped but not named");
    }
    for expected in [
        "deterministic.goal_indicators.cases[].neighborhood_read.genomes",
        "deterministic.goal_indicators.cases[].drift_depth.readings[].opportunities",
        "deterministic.goal_indicators.cases[].mutation_value_totals_by_operator",
    ] {
        assert!(omitted.contains(&expected.to_string()), "{expected}");
    }
}

#[test]
fn loader_rejects_v1_summaries_and_conversion_accepts_only_v1() {
    let dir = Temp::new();
    let raw_path = dir.0.join("raw.json");
    let v1_path = dir.0.join("v1.json");
    let v2_path = dir.0.join("v2.json");
    let raw = synthetic_full_report();
    std::fs::write(&raw_path, &raw).unwrap();
    write_v1_summary(&raw, &raw_path, &v1_path);
    let current: bench::Report = serde_json::from_slice(&raw).unwrap();
    let error = bench::compare_against_path(&current, &v1_path).unwrap_err();
    assert!(error.contains("summary version 1"), "{error}");
    assert!(error.contains("--from-summary-v1"), "{error}");

    artifacts::convert_summary_v1(&v1_path, &v2_path).unwrap();
    assert!(bench::compare_against_path(&current, &v2_path).is_ok());
    let again = dir.0.join("again.json");
    assert!(artifacts::convert_summary_v1(&v2_path, &again)
        .unwrap_err()
        .contains("version 1"));
    assert!(artifacts::convert_summary_v1(&raw_path, &again).is_err());
    assert!(artifacts::convert_summary_v1(&v1_path, &v1_path).is_err());
    assert!(!again.exists());
}

/// A committed v1 summary (the T10.F10 oracle copy) predates the pass
/// counters: they are absent, not null. Its whole-kept blocks must come out of
/// the v1 route JSON-equal to the stored ones, so an absent counter stays
/// absent and an explicit `null` stays `null`. A block the typed model cannot
/// carry unchanged is refused rather than rewritten.
#[test]
fn v1_route_keeps_stored_whole_blocks_as_found() {
    const WHOLE: [&str; 9] = [
        "kind",
        "source_schema_version",
        "feature",
        "environment",
        "comparison",
        "comparison_inputs",
        "measurement_evidence",
        "raw",
        "claims",
    ];
    let stored: Value =
        serde_json::from_slice(include_bytes!("fixtures/stored-summary-v1.json")).unwrap();
    let counters = &stored["comparison_inputs"]["per_creature_tick"];
    assert!(counters.get("passes").is_none() && counters.get("decided_passes").is_none());
    let mut explicit_null = stored.clone();
    explicit_null["comparison_inputs"]["per_creature_tick"]["decided_passes"] = Value::Null;

    let dir = Temp::new();
    for (name, v1) in [("absent", &stored), ("null", &explicit_null)] {
        let v1_path = dir.0.join(format!("{name}-v1.json"));
        let v2_path = dir.0.join(format!("{name}-v2.json"));
        std::fs::write(&v1_path, serde_json::to_vec_pretty(v1).unwrap()).unwrap();
        artifacts::convert_summary_v1(&v1_path, &v2_path).unwrap();
        let mut v2: Value = serde_json::from_slice(&std::fs::read(&v2_path).unwrap()).unwrap();
        for key in WHOLE {
            assert_eq!(v2[key], v1[key], "{name}: {key}");
        }
        v2["conversion"]
            .as_object_mut()
            .unwrap()
            .remove("from_summary_v1")
            .unwrap();
        assert_eq!(v2["conversion"], v1["conversion"], "{name}: conversion");
    }

    // `SuppliedEvidence` would write its absent optional fields as `null`.
    let mut partial = stored.clone();
    partial["conversion"]["supplied_evidence"] = json!({"source": "fixture"});
    let v1_path = dir.0.join("partial-v1.json");
    let v2_path = dir.0.join("partial-v2.json");
    std::fs::write(&v1_path, serde_json::to_vec(&partial).unwrap()).unwrap();
    let error = artifacts::convert_summary_v1(&v1_path, &v2_path).unwrap_err();
    assert!(error.contains("conversion"), "{error}");
    assert!(!v2_path.exists());
}

/// The saved progress-page trace (A1) is the page's read set. A v1
/// `deterministic` block holding exactly those paths, each leaf a unique
/// sentinel, projects to a v2 block where every path still resolves to its
/// sentinel; `neighborhood_read.genomes` alone becomes `genome_count`.
#[test]
fn v2_keeps_every_progress_page_read() {
    let trace = include_str!("fixtures/progress-page-read-set.txt");
    let paths: Vec<Vec<&str>> = trace
        .lines()
        .filter(|path| !path.ends_with(".length"))
        .map(|path| path.strip_prefix("S.").unwrap().split('.').collect())
        .collect();
    let genomes = [
        "deterministic",
        "goal_indicators",
        "cases[]",
        "neighborhood_read",
        "genomes",
    ];
    let is_leaf = |path: &[&str]| {
        let path = path.join(".");
        !trace.lines().any(|other| {
            other[2..].starts_with(&format!("{path}."))
                || other[2..].starts_with(&format!("{path}[]"))
        })
    };
    fn slot<'a>(mut value: &'a mut Value, path: &[&str]) -> &'a mut Value {
        for segment in path {
            let (key, row) = match segment.strip_suffix("[]") {
                Some(key) => (key, true),
                None => (*segment, false),
            };
            if !key.is_empty() {
                if !value.is_object() {
                    *value = json!({});
                }
                value = value
                    .as_object_mut()
                    .unwrap()
                    .entry(key)
                    .or_insert(Value::Null);
            }
            if row {
                if !value.is_array() {
                    *value = json!([Value::Null]);
                }
                value = &mut value.as_array_mut().unwrap()[0];
            }
        }
        value
    }
    let mut v1 = json!({});
    for path in &paths {
        if is_leaf(path) {
            *slot(&mut v1, path) = json!(path.join("."));
        }
    }
    *slot(&mut v1, &genomes) = json!([{"rank": 0}, {"rank": 1}, {"rank": 2}]);

    let v2 = artifacts::project_deterministic(&v1["deterministic"]);
    fn resolve<'a>(mut value: &'a Value, path: &[&str]) -> Option<&'a Value> {
        for segment in path {
            let (key, row) = match segment.strip_suffix("[]") {
                Some(key) => (key, true),
                None => (*segment, false),
            };
            if !key.is_empty() {
                value = value.get(key)?;
            }
            if row {
                value = value.get(0)?;
            }
        }
        Some(value)
    }
    let dir = Temp::new();
    let raw_path = dir.0.join("raw.json");
    std::fs::write(&raw_path, synthetic_full_report()).unwrap();
    let header = serde_json::to_value(
        artifacts::summarize(&synthetic_full_report(), &raw_path, &provenance()).unwrap(),
    )
    .unwrap();
    for path in &paths {
        let label = path.join(".");
        if path[0] != "deterministic" {
            // Header blocks are kept whole; the synthetic report measures them.
            assert!(
                header.get(path[0].trim_end_matches("[]")).is_some(),
                "{label}"
            );
            continue;
        }
        if path.starts_with(&genomes) {
            let read = resolve(&v2, &genomes[1..4]).unwrap();
            assert_eq!(read["genome_count"], 3);
            assert!(read.get("genomes").is_none());
            continue;
        }
        let resolved = resolve(&v2, &path[1..]).unwrap_or_else(|| panic!("{label} is dropped"));
        if is_leaf(path) {
            assert_eq!(resolved, &json!(label), "{label}");
        }
    }
}

#[test]
fn bench_summarize_converts_a_v1_summary_without_provenance() {
    let dir = Temp::new();
    let raw_path = dir.0.join("raw.json");
    let raw = synthetic_full_report();
    std::fs::write(&raw_path, &raw).unwrap();
    write_v1_summary(&raw, &raw_path, &dir.0.join("v1.json"));
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_v3-cli"))
            .args(TELEMETRY_OFF)
            .current_dir(&dir.0)
            .arg("bench-summarize")
            .args(args)
            .output()
            .unwrap()
    };
    let converted = run(&["--from-summary-v1", "v1.json", "--out", "v2.json"]);
    assert!(
        converted.status.success(),
        "{}",
        String::from_utf8_lossy(&converted.stderr)
    );
    let v2: Value = serde_json::from_slice(&std::fs::read(dir.0.join("v2.json")).unwrap()).unwrap();
    assert_eq!(v2["summary_version"], 2);
    assert_eq!(v2["raw"]["sha256"], artifacts::sha256(&raw));
    assert!(v2["conversion"]["from_summary_v1"]["sha256"].is_string());
    // One source per conversion: a full report needs its provenance, and the
    // two inputs never combine.
    assert!(!run(&["--input", "raw.json", "--out", "x.json"])
        .status
        .success());
    assert!(!run(&[
        "--from-summary-v1",
        "v1.json",
        "--input",
        "raw.json",
        "--out",
        "x.json"
    ])
    .status
    .success());
    assert!(!dir.0.join("x.json").exists());
}

#[test]
fn bench_summarize_converts_a_full_report_with_provenance() {
    let dir = Temp::new();
    let raw = synthetic_full_report();
    std::fs::write(dir.0.join("raw.json"), &raw).unwrap();
    std::fs::write(
        dir.0.join("provenance.json"),
        serde_json::to_vec(&provenance()).unwrap(),
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_v3-cli"))
        .args(TELEMETRY_OFF)
        .current_dir(&dir.0)
        .args([
            "bench-summarize",
            "--input",
            "raw.json",
            "--out",
            "summary.json",
            "--provenance",
            "provenance.json",
        ])
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let summary: Value =
        serde_json::from_slice(&std::fs::read(dir.0.join("summary.json")).unwrap()).unwrap();
    assert_eq!(summary["summary_version"], 2);
    assert_eq!(summary["raw"]["sha256"], artifacts::sha256(&raw));
}

#[test]
fn project_v2_rejects_a_version_1_summary_of_another_kind() {
    let dir = Temp::new();
    let raw_path = dir.0.join("raw.json");
    let raw = synthetic_full_report();
    std::fs::write(&raw_path, &raw).unwrap();
    let mut v1 = artifacts::summarize_v1(&raw, &raw_path, &provenance()).unwrap();
    v1.kind = "not-a-benchmark-summary".into();

    let error = artifacts::project_v2(v1).unwrap_err();

    assert!(error.contains("requires a summary version 1"), "{error}");
}

#[test]
fn from_summary_v1_rejects_a_version_1_header_of_another_kind_before_parsing() {
    let dir = Temp::new();
    let input = dir.0.join("other.json");
    std::fs::write(&input, br#"{"kind":"other","summary_version":1}"#).unwrap();

    let error = artifacts::convert_summary_v1(&input, &dir.0.join("v2.json")).unwrap_err();

    assert!(error.contains("--from-summary-v1 requires"), "{error}");
    assert!(!dir.0.join("v2.json").exists());
}
