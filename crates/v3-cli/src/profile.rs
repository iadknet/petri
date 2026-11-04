//! The profiling harness behind `v3-cli profile-ticks`: a default-config
//! world of the given size and population seeded with [`SEED`], or one goal
//! world's resolved config at its recipe seed, run for the given ticks with
//! the time spent in the tick loop measured.
//!
//! CPU profiling with samply, on the `profiling` build:
//!
//! ```sh
//! cargo build --profile profiling -p v3-cli
//! samply record ./target/profiling/v3-cli profile-ticks --telemetry off \
//!     [--ticks 500] [--creatures 500] [--world-size 200]
//! ```
//!
//! Heap allocation profiling with dhat, through the `dhat-heap` feature:
//!
//! ```sh
//! cargo run -p v3-cli --features dhat-heap -- profile-ticks --telemetry off [--ticks 500]
//! ```
//!
//! A memory reading of a live population (T33.F02): `--goal-world <name>
//! --hold` runs the goal world as the goal profile seeds and ticks it, then
//! prints one stderr line with the pid, tick, population and brain totals
//! and holds the population in memory until stdin closes.

use std::fmt;
use std::io::Read;
use std::path::Path;
use std::str::FromStr;
use std::time::{Duration, Instant};

use v3_core::config::SimulationConfig;
use v3_core::neighborhood::population::{BrainTotals, PopulationCensus};
use v3_core::simulation::seeding::seed_simulation;
use v3_core::simulation::tick::run_tick;

use crate::bench::{goal_world_configs, GoalCase};

/// The seed every default-config profiling run uses.
pub const SEED: u64 = 42;

/// One goal world, named on the command line by its recipe file's stem
/// (`confluence` for `experiments/worlds/confluence.json`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GoalWorld(usize);

impl GoalWorld {
    /// The world's case (recipe seed, digest) and resolved config, exactly
    /// as the goal profile runs it.
    #[must_use]
    pub fn resolve(self) -> (GoalCase, SimulationConfig) {
        goal_world_configs().swap_remove(self.0)
    }
}

fn recipe_stem(case: &GoalCase) -> &str {
    Path::new(&case.recipe_path)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or(&case.recipe_path)
}

impl FromStr for GoalWorld {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        let cases = goal_world_configs();
        cases
            .iter()
            .position(|(case, _)| recipe_stem(case) == name)
            .map(Self)
            .ok_or_else(|| {
                let names: Vec<&str> = cases.iter().map(|(case, _)| recipe_stem(case)).collect();
                format!("unknown goal world {name:?}; expected one of {names:?}")
            })
    }
}

/// The world a profiling run seeds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Workload {
    /// The default config on a square world of `world_size` cells a side
    /// with `creatures` founders, seeded with [`SEED`].
    Sized { creatures: u32, world_size: u16 },
    /// One goal world's resolved config at its recipe seed.
    Goal(GoalWorld),
}

impl fmt::Display for Workload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::Sized {
                creatures,
                world_size,
            } => write!(f, "{creatures} creatures, {world_size}x{world_size} world"),
            Self::Goal(world) => {
                let (case, _) = world.resolve();
                write!(f, "goal world {} at seed {}", recipe_stem(&case), case.seed)
            }
        }
    }
}

/// The workload, the ticks run, and whether the run holds its population
/// after the last tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    pub ticks: u64,
    pub workload: Workload,
    pub hold: bool,
}

impl Options {
    /// The workload's normalized config: the default config with the world
    /// size and founder count applied, or the goal world's resolved config.
    #[must_use]
    pub fn config(&self) -> SimulationConfig {
        match self.workload {
            Workload::Sized {
                creatures,
                world_size,
            } => {
                let mut config = SimulationConfig::default();
                config.world.width = world_size;
                config.world.height = world_size;
                config.population.initial_creatures = creatures;
                config.normalize();
                config
            }
            Workload::Goal(world) => world.resolve().1,
        }
    }

    /// The seed the run uses: [`SEED`], or the goal world's recipe seed.
    #[must_use]
    pub fn seed(&self) -> u64 {
        match self.workload {
            Workload::Sized { .. } => SEED,
            Workload::Goal(world) => world.resolve().0.seed,
        }
    }
}

/// What one profiling run measured.
#[derive(Debug, Clone, Copy)]
pub struct Outcome {
    /// Wall time of the tick loop alone; seeding is outside it.
    pub elapsed: Duration,
    /// The simulation tick after the last tick ran.
    pub tick: u64,
    pub creatures_remaining: usize,
    /// The surviving population's brain totals.
    pub totals: BrainTotals,
}

/// Seeds the workload's world, runs its ticks, and calls `while_alive` with
/// the outcome before the simulation drops, so a hold keeps the population
/// in memory.
pub fn run(options: &Options, while_alive: impl FnOnce(&Outcome)) -> Outcome {
    let mut sim = seed_simulation(options.config(), options.seed());
    let start = Instant::now();
    for _ in 0..options.ticks {
        run_tick(&mut sim, &mut None);
    }
    let elapsed = start.elapsed();
    let census = PopulationCensus::of(&sim);
    let outcome = Outcome {
        elapsed,
        tick: sim.tick,
        creatures_remaining: census.population(),
        totals: census.brain_totals(),
    };
    while_alive(&outcome);
    outcome
}

/// The one stderr line a hold prints before it waits.
#[must_use]
pub fn hold_line(pid: u32, outcome: &Outcome) -> String {
    format!(
        "Holding: pid {pid} tick {} population {} graph_nodes {} wired_sinks {}; close stdin to exit",
        outcome.tick,
        outcome.creatures_remaining,
        outcome.totals.graph_nodes,
        outcome.totals.wired_sinks
    )
}

/// Prints the hold line and waits until `input` closes.
///
/// # Errors
///
/// When reading `input` fails.
pub fn hold(outcome: &Outcome, mut input: impl Read) -> std::io::Result<()> {
    eprintln!("{}", hold_line(std::process::id(), outcome));
    std::io::copy(&mut input, &mut std::io::sink()).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain_run(
        config: SimulationConfig,
        seed: u64,
        ticks: u64,
    ) -> v3_core::simulation::Simulation {
        let mut sim = seed_simulation(config, seed);
        for _ in 0..ticks {
            run_tick(&mut sim, &mut None);
        }
        sim
    }

    #[test]
    fn profile_run_ticks_a_small_world_and_reports_its_population() {
        let options = Options {
            ticks: 2,
            workload: Workload::Sized {
                creatures: 10,
                world_size: 20,
            },
            hold: false,
        };
        let config = options.config();
        assert_eq!((config.world.width, config.world.height), (20, 20));
        assert_eq!(config.population.initial_creatures, 10);
        assert_eq!(options.seed(), SEED);

        let sim = plain_run(config, SEED, options.ticks);
        let outcome = run(&options, |_| {});

        assert_eq!(outcome.creatures_remaining, sim.creatures.len());
        assert!(outcome.creatures_remaining > 0);
    }

    /// A selected goal world runs its resolved config at its recipe seed:
    /// the run's tick, population and brain totals are those of a plain
    /// `seed_simulation` + `run_tick` loop over the goal profile's case, and
    /// `while_alive` sees them before the run returns.
    #[test]
    fn a_goal_world_run_matches_a_plain_seeded_loop_over_its_case() {
        let world: GoalWorld = "confluence".parse().expect("a goal world");
        let options = Options {
            ticks: 1,
            workload: Workload::Goal(world),
            hold: false,
        };
        let (case, config) = goal_world_configs()
            .into_iter()
            .find(|(case, _)| case.recipe_path == "experiments/worlds/confluence.json")
            .expect("the confluence case");
        assert_eq!(options.seed(), case.seed);
        assert_eq!(
            v3_core::config::config_digest(&options.config()),
            case.config_digest
        );

        let sim = plain_run(config, case.seed, options.ticks);
        let census = PopulationCensus::of(&sim);
        let mut seen = None;
        let outcome = run(&options, |outcome| seen = Some(outcome.totals));

        assert_eq!(outcome.tick, sim.tick);
        assert_eq!(outcome.creatures_remaining, census.population());
        assert!(outcome.creatures_remaining > 0);
        assert_eq!(outcome.totals, census.brain_totals());
        assert_eq!(seen, Some(outcome.totals));
    }

    #[test]
    fn an_unknown_goal_world_names_the_known_ones() {
        let error = "nowhere".parse::<GoalWorld>().unwrap_err();
        assert!(error.contains("confluence"), "{error}");
        assert!(error.contains("orchards-in-grassland"), "{error}");
    }

    #[test]
    fn the_hold_line_carries_pid_tick_population_and_totals() {
        let outcome = Outcome {
            elapsed: Duration::ZERO,
            tick: 2_000,
            creatures_remaining: 9_876,
            totals: BrainTotals {
                graph_nodes: 12_000,
                wired_sinks: 170_000,
            },
        };
        assert_eq!(
            hold_line(77, &outcome),
            "Holding: pid 77 tick 2000 population 9876 graph_nodes 12000 \
             wired_sinks 170000; close stdin to exit"
        );
    }

    #[test]
    fn a_hold_returns_once_its_input_closes() {
        let outcome = Outcome {
            elapsed: Duration::ZERO,
            tick: 1,
            creatures_remaining: 1,
            totals: BrainTotals::default(),
        };
        hold(&outcome, &b"anything"[..]).expect("an in-memory input reads to its end");
    }
}
