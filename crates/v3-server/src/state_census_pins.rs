//! Census pins (T30.F13): the population values the status and health
//! payloads carry, pinned on a living and an empty population against the
//! code before the censuses moved into core's readers. Only the call
//! expressions may change, never the literals, except under a predeclared
//! re-pin. T25.F12 commit 2 (the learning catalog and birth draws move the
//! living population) re-pinned `LIVING_PIN`; on that population T30.F15's
//! readers (mean energy and effective lineage count as `f64`, cast to `f32`)
//! round the mean energy's last bits apart from the old `f32` sum. T28.F01
//! commit 2 (kind draws `0..6`, sink draws 57 / 128, field draws `0..7`)
//! re-pinned `LIVING_PIN`, and commit 3 (bucket draws `0..34`) again.

use super::*;
use crate::query::cache::build_food_fertility_u8;
use v3_core::simulation::run_tick;

pub(super) fn frame_of(sim: Simulation) -> WsFrame {
    let cached_fertility_u8 = build_food_fertility_u8(sim.world.food());
    let handle = SimHandle {
        sim,
        status: SimulationStatus::Paused,
        active_trace: None,
        #[cfg(feature = "telemetry")]
        window_trace: None,
        cached_fertility_u8,
    };
    build_ws_frame(&handle)
}

/// `(status mean energy, health mean energy, complexity mean)` as `f32`
/// bits, the integer census fields, the `f32` means as bits, and the live VM
/// world-input reads in key order.
fn census_fields(frame: &WsFrame) -> String {
    let health = &frame.health;
    let reads: std::collections::BTreeMap<_, _> =
        health.vm_live_read_world_inputs_current.iter().collect();
    format!(
        "status.mean_energy={:#x} health.mean_energy={:#x} complexity={:#x}/{}/{} \
         generation={:#x}/{} genome_size={:#x} lineages={}/{:#x} world_inputs_read={:#x} \
         population={}/{} vm_reads={reads:?}",
        frame.status.mean_energy.to_bits(),
        health.mean_energy.to_bits(),
        health.genome_complexity_mean.to_bits(),
        health.genome_complexity_min,
        health.genome_complexity_max,
        health.generation_mean.to_bits(),
        health.generation_max,
        health.genome_size_mean.to_bits(),
        health.lineages_alive,
        health.lineages_effective.to_bits(),
        health.world_inputs_read_mean.to_bits(),
        frame.status.population,
        health.population,
    )
}

fn living() -> Simulation {
    let mut config = SimulationConfig::default();
    config.world.width = 40;
    config.world.height = 40;
    config.population.initial_creatures = 48;
    let mut sim = seed_simulation(config, 29);
    for _ in 0..40 {
        run_tick(&mut sim, &mut None);
    }
    sim
}

#[test]
fn the_status_and_health_census_keeps_its_pre_move_values() {
    let measured = census_fields(&frame_of(living()));
    println!("PIN {measured}");
    assert_eq!(measured, LIVING_PIN);
}

#[test]
fn an_empty_population_keeps_its_pre_move_census_values() {
    let mut config = SimulationConfig::default();
    config.world.width = 16;
    config.world.height = 16;
    config.population.initial_creatures = 0;
    let measured = census_fields(&frame_of(seed_simulation(config, 29)));
    println!("PIN {measured}");
    assert_eq!(measured, EMPTY_PIN);
}

/// Each payload's `f32` mean energy and effective lineage count is the
/// reader's value cast, on energies whose `f32` sum would round them away,
/// and `0` on an empty population. Exact equality: the payload only casts.
#[test]
fn the_payloads_cast_the_readers_mean_energy_and_effective_lineages() {
    let mut sim = living();
    for (creature, energy) in sim
        .creatures
        .values_mut()
        .zip([16_777_216.0_f32].into_iter().chain(std::iter::repeat(1.0)))
    {
        creature.energy = energy;
    }
    let census = PopulationCensus::of(&sim);
    let mean_energy = census.mean_energy().expect("a living population") as f32;
    let effective = CladeCensus::of(census.lineage_ids())
        .effective_lineages()
        .expect("a living population") as f32;
    let frame = frame_of(sim);
    assert_eq!(frame.status.mean_energy.to_bits(), mean_energy.to_bits());
    assert_eq!(frame.health.mean_energy.to_bits(), mean_energy.to_bits());
    assert_eq!(
        frame.health.lineages_effective.to_bits(),
        effective.to_bits()
    );

    let mut config = SimulationConfig::default();
    config.population.initial_creatures = 0;
    let empty = frame_of(seed_simulation(config, 29));
    assert_eq!(empty.status.mean_energy.to_bits(), 0.0_f32.to_bits());
    assert_eq!(empty.health.mean_energy.to_bits(), 0.0_f32.to_bits());
    assert_eq!(empty.health.lineages_effective.to_bits(), 0.0_f32.to_bits());
}

/// Re-pinned by T29.F02: the 85-unit founder and the body's own supply move
/// the living population. Re-pinned by T29.F03: the 87-unit founder and the
/// two memory-mask genes' draws move it again (population 92 -> 95).
/// Re-pinned by T29.F04: the body default 0.1 draws more body events per
/// birth and moves it again (population 95 -> 94). Re-pinned by T31.F02:
/// the 34-operator Graph catalog at weight 77, the expectation-rate birth
/// draw and the reward law against the expectation move it again
/// (population 93 -> 92).
const LIVING_PIN: &str = "status.mean_energy=0x41f42b9c health.mean_energy=0x41f42b9c complexity=0x4274bd38/61/64 generation=0x3f242c86/1 genome_size=0x42ae3d38 lineages=45/0x42276040 world_inputs_read=0x40000000 population=92/92 vm_reads={}";
const EMPTY_PIN: &str = "status.mean_energy=0x0 health.mean_energy=0x0 complexity=0x0/0/0 generation=0x0/0 genome_size=0x0 lineages=0/0x0 world_inputs_read=0x0 population=0/0 vm_reads={}";
