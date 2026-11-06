//! Pins the sampled trajectory, including stochastic descendants and actions.
//! Telemetry and wall-clock fields are deliberately excluded.
//!
//! The digest below pins the current production-default trajectory after two
//! runs agree. Intentional changes to production defaults must update it only
//! after the new trajectory has been reproduced. T11.F20 re-pinned the
//! first digest after two agreeing runs: its fixture moved from the retired
//! two-to-four-event per-birth rule to `per_unit_rate = 0.03`. T11.F25
//! re-pinned both digests: the `AddGraphEdge` surface draw skips the
//! undecoded parameter sinks (restoring that draw alone restores both old
//! digests). The food-fixture fix re-pinned both digests: the fixtures'
//! full initial food coverage now reaches the seeder through `types[0]`
//! (it had been written to the retired shared copy, leaving coverage at the
//! 0.54 default); dropping those two lines restores both old digests.
//! T11.F27 re-pinned the first digest on top of that fix for the serialized
//! genome shape alone (three `ActionParam(ActionParamField)` sinks, 94 sinks
//! per graph); the digest recomputed without genome bytes matches the
//! food-fixture tree, so T11.F27 did not move the simulation.
//! T24.F01 re-pinned both digests: `grow` keeps spread into occupied cells
//! (the accumulate at ecology.rs line 495); restoring the assignment alone
//! restores both old digests.
//! T24.F02 re-pinned both digests: food draws come from the keyed per-cell
//! stream instead of the run RNG, so every later run-RNG draw shifts.
//! T03.F12 re-pinned both digests after two agreeing runs: every birth is
//! delivered one founder gestation later. Each test also runs the fixture at
//! gestation rate 0.0, the kept equivalence evidence that rate 0.0 is the
//! pre-gestation engine (the T24.F02 digests until T20.F16).
//! Re-pinned by T20.F16 after two agreeing runs: Graph-node `Add` draws three
//! more numbers and appends a vote edge, which moves all four digests.
//! Re-pinned by T11.F29 after two agreeing runs: the `AddFeedbackRoute`
//! entry remaps every topology draw, which moves all four digests.
//! Re-pinned by T16.F02 after two agreeing runs: every Eat pays the 0.05
//! effort, a reproduce attempt pays its effort before the gates, and the
//! failed-action penalty is gone, which moves all four digests.
//! Re-pinned after two agreeing runs for the effort-cost defaults, 2026-10-10:
//! floor 0.4, attempt 1.0, move 1.6, which moves all four digests.
//! Re-pinned by T11.F31 after two agreeing runs: five ring projection
//! operators join the Graph catalog, which changes every Graph-domain draw
//! and moves all four digests.
//! Re-pinned by T11.F30 after two agreeing runs: the founder heading draws
//! shift the run RNG and the three drive sinks remap every sink and surface
//! draw, which moves all four digests.
//! Re-pinned by T02.F08 after two agreeing runs: every graph genome carries
//! the `EatLeaveShare` sink, the surface and opcode-25 draws widen, and the
//! ±1 field nudge lands on a field of a different meaning, which moves the
//! two sampled digests; the applied-behavior guard digests hold.
//! Re-pinned 2026-10-12 after two agreeing runs, when T20.F04 whole-family
//! recruitment and T20.F05 refinement became production defaults: two more
//! Graph operators change every Graph-domain draw, which moves all four
//! digests.
//! Re-pinned by T25.F02 commit 1 after two agreeing runs: the unit rule
//! changes the per-birth draw count through `genome_size()`, and the anchor
//! 80 the replication multiplier and gestation, which moves all four digests
//! (sampled 1d2ecdf7... -> 2f255722..., rate 0.0 1e29f964... -> a44c5736...;
//! guard 8d8a3874... -> d04ad654..., rate 0.0 fb71cb3b... -> b97baeec...);
//! the old size rule and anchor 97 together restore.
//! Re-pinned by T25.F02 commit 2 after two agreeing runs: the default rate
//! 0.005 -> 0.0060625 moves both guard digests, which run at the default
//! rate (d04ad654... -> 2d0116fe..., gestation rate 0.0 b97baeec... ->
//! 61b219b0...); the sampled digests run at rate 0.03 and hold; rate 0.005
//! restores.
//! Re-pinned by T25.F03 commit 1 (text only) after two agreeing runs: the
//! genome JSON names `own_weight` and serializes edge memberships, which
//! moves the two sampled digests (2f255722... -> 8cad8472..., gestation rate
//! 0.0 a44c5736... -> e46c2e81...); the guard digests hold. The sampled
//! digest recomputed without genome bytes is ef1d2719... (rate 0.0
//! f01286e7...) at the merge base and after the commit, so the commit moved
//! no simulation; reverting the key rename restores both old digests.
//! Re-pinned by T25.F03 commit 2 after two agreeing runs: ring projections
//! become `Ring` edge groups, so a projection-creating draw writes a group of
//! eight members into the genome text, which moves the two sampled digests
//! (8cad8472... -> 545c5490..., gestation rate 0.0 e46c2e81... ->
//! b5c8617d...). The sampled digest without genome bytes holds (ef1d2719...,
//! rate 0.0 f01286e7...), the guard digests hold, and with
//! `mutation.per_unit_rate` 0 the sampled run is byte-identical across the
//! commit, genome bytes included (a81e66c5..., gestation rate 0.0
//! 17189f7a...); reverting the commit restores both old digests.
//! Re-pinned by T25.F04 commit 1: `AddDirectionPairGroup` joins the Graph
//! default arm (weight 56 -> 58) and remaps every Graph draw, moving all four
//! digests (sampled 545c5490... -> f9778798..., gestation rate 0.0
//! b5c8617d... -> ac6b54b7...; guard 2d0116fe... -> 45759536..., rate 0.0
//! 61b219b0... -> 0ec61ea2...). With `mutation.per_unit_rate` 0 the sampled
//! run is byte-identical across the commit (a93d6b87..., gestation rate 0.0
//! 527a14e0...), and removing the catalog entry alone restores all four.
//! Re-pinned by T25.F05 commit 1 after two agreeing runs: the three creature
//! families merge into one 36-wide `NearbyCreature` reference, so the
//! sampler's draws at indices 11 and 12 and recruitment's slot draw change
//! and a creature reference serializes under one tag, which moves the two
//! sampled digests (f9778798... -> 326c6267..., gestation rate 0.0
//! ac6b54b7... -> e9374ffc...); the guard digests hold. With
//! `mutation.per_unit_rate` 0 the sampled run is byte-identical across the
//! commit (a93d6b87..., gestation rate 0.0 527a14e0...).
//! Re-pinned by T25.F05 commit 2 after two agreeing runs: recruitment's
//! family universe lists `NearbyCreature` three times, which remaps every
//! recruitment family draw and moves the two sampled digests (326c6267... ->
//! b6aa8164..., gestation rate 0.0 e9374ffc... -> f251417b...); the guard
//! digests hold, and with `mutation.per_unit_rate` 0 the sampled run is
//! byte-identical (a93d6b87..., gestation rate 0.0 527a14e0...).
//! Re-pinned by T25.F06 commit 2 after two agreeing runs: the plasticity
//! operators draw one edge among edges on both surfaces, which changes every
//! plasticity draw, and the hash reads the learned state's view in place of
//! the deleted storage (empty for a creature without a plastic edge, where
//! the retired birth scaffold serialized one empty row per compute node).
//! The sampled digests move (b6aa8164... -> bc6cee03..., gestation rate 0.0
//! f251417b... -> bde1dbeb...) and the rate-0.0 guard moves (0ec61ea2... ->
//! a8ef1c4a...); the default guard holds. With `mutation.per_unit_rate` 0
//! the sampled run with learned-state bytes moves once, by that empty-state
//! representation alone (a93d6b87... -> bd8dca14..., gestation rate 0.0
//! 527a14e0... -> d3b71fcd...), and without them is byte-identical across
//! the commit (633e120e..., gestation rate 0.0 f49b5c17...).
//! Re-pinned by T25.F07 commit 1 (text only) after two agreeing runs: every
//! member's JSON names its `scope` and every group's its `inherit_scale`,
//! which moves the two sampled digests (bc6cee03... -> 63d2f57d...,
//! gestation rate 0.0 bde1dbeb... -> a3b599b9...); the guard digests hold.
//! The sampled digest without genome bytes is 9e21186e... (rate 0.0
//! 53b0c507...) at the merge base and after the commit, and with
//! `mutation.per_unit_rate` 0 the sampled run is byte-identical
//! (bd8dca14..., gestation rate 0.0 d3b71fcd...).
//! Re-pinned by T25.F07 commit 2 after two agreeing runs: learned group
//! creation, the scope coin and `SetScope` change every Graph draw, groups
//! learn, and the learned row carries the initialized learned scales after
//! the edge items, which moves all four digests (sampled 63d2f57d... ->
//! 38f68975..., gestation rate 0.0 a3b599b9... -> 0d037fb0...; guard
//! 45759536... -> 31bd6e95..., rate 0.0 a8ef1c4a... -> ec2e084d...). With
//! `mutation.per_unit_rate` 0 the sampled run is byte-identical
//! (bd8dca14..., gestation rate 0.0 d3b71fcd...): no founder-based change.
//! Re-pinned by T25.F08 commit 1 after two agreeing runs: deleting
//! `RefineHeritableStructure` drops weight 4 from the enabled Graph catalog
//! (65 -> 61) and changes every Graph draw, which moves all four digests
//! (sampled f55ad21d... was 38f68975..., gestation rate 0.0 872113ec... was
//! 0d037fb0...; guard dc32a1fa... was 31bd6e95..., rate 0.0 d61cf3eb... was
//! ec2e084d...).
//! Re-pinned by T25.F08 commit 2 after two agreeing runs: the randomized
//! creation operators and `DetachGraphEdge` join the Graph catalog (enabled
//! weight 61 -> 67) and remap every Graph draw, which moves all four digests
//! (sampled f55ad21d... -> 9458abf6..., gestation rate 0.0 872113ec... ->
//! a187a3fe...; guard dc32a1fa... -> 3d299de5..., rate 0.0 d61cf3eb... ->
//! 7d7ae0e2...).
//! Re-pinned by T25.F09 commit 1 (text only): every plastic edge's and
//! every group's JSON names its `retention`, which moves the two sampled
//! digests (9458abf6... -> 5beb9f71..., gestation rate 0.0 a187a3fe... ->
//! 23a0754d...); the guard digests hold. The sampled digest without genome
//! bytes is 146fe823... (rate 0.0 4eb8afe8...) at the merge base and after
//! the commit.
//! Re-pinned by T25.F09 commit 3 after two agreeing runs: the six retention
//! operators join the Graph catalog (enabled weight 67 -> 79) and remap
//! every Graph draw, which moves all four digests (sampled 5beb9f71... ->
//! fd1d7d5a..., gestation rate 0.0 23a0754d... -> b60acab7...; guard
//! 3d299de5... -> cca5541d..., rate 0.0 7d7ae0e2... -> 55e51cf0...).
//! Re-pinned by T25.F10 commit 1 after two agreeing runs: a recruited pair
//! gene's facts become fact members (genome text names their membership,
//! and they join the gene's mutation targets), which moves the sampled
//! digest (fd1d7d5a... -> 23580944...); the gestation-rate-0.0 sampled
//! digest and both guard digests hold.
//! Re-pinned by T25.F10 commit 2 after two agreeing runs: a gene costs one
//! unit and its members nothing, so every grouped genome's supply draw,
//! carry cost, replication multiplier and gestation move, which moves all
//! four digests (sampled 23580944... -> 66daa632..., gestation rate 0.0
//! b60acab7... -> 449159b3...; guard cca5541d... -> 15de1150..., rate 0.0
//! 55e51cf0... -> 919473fb...); the founder-only viability digests hold.
//! Re-pinned by T27.F01 (rebase: T27.F01 combined with T26.F01 + T25.F10)
//! after two agreeing runs: the `NearbyCreature` family is 40 wide (slot
//! fields 7 to 9 sense colour where lineage and similarity stood), a slot
//! recruitment places 20 edges, the key draw is `gen_range(0..30)` over the
//! one bucket table and the universe follows the table order, which moves
//! all four digests (sampled 66daa632... -> a5a9f6e4..., gestation rate 0.0
//! 449159b3... -> 95ef1cbb...; guard 15de1150... -> c7e77b62..., rate 0.0
//! 919473fb... -> 7488a15f...). With `mutation.per_unit_rate` 0 the sampled
//! run is byte-identical (bd8dca14..., gestation rate 0.0 d3b71fcd...).
//! Re-pinned by T26.F02 after two agreeing runs: every birth draws the
//! capacity chance after the kin-tag draw, which shifts every later draw and
//! moves all four digests (sampled a5a9f6e4... -> e145bf0f..., gestation
//! rate 0.0 95ef1cbb... -> 5e94f066...; guard c7e77b62... -> fd13dc02...,
//! rate 0.0 7488a15f... -> a0579f08...). With the capacity draw removed all
//! four digests hold: every founder sits at the reference, so the cap, move
//! and upkeep rules and the sensor scale are today's. Re-pinned by the
//! T26.F02 sweep defaults (beta 0.5 -> 1.0, u 0.0005 -> 0.002) after two
//! agreeing runs (sampled e145bf0f... -> 4d34eae0..., rate 0.0 5e94f066...
//! -> bf1ce9a1...; guard fd13dc02... -> 5cbdceed..., rate 0.0 a0579f08...
//! -> 5067bc4b...); restoring (0.5, 0.0005) restores all four.
//! Re-pinned by T27.F03 commit 1 (text only, sink serde and `Debug` shape)
//! after two agreeing runs: a directed vote sink serializes as
//! `{"Directed":["Move",3]}` where `{"Move":3}` stood, which moves the two
//! sampled digests (4d34eae0... -> 3a4846f3..., gestation rate 0.0
//! bf1ce9a1... -> 5a9ed31a...); the guard digests hold, and mapping the
//! genome text back to the old shape restores both old sampled digests.
//! Re-pinned by T27.F03 commit 3 (share draws per birth; `StealEffort`; the
//! share rule) after two agreeing runs: every birth draws the steal and give
//! share chances after the capacity draw, which shifts every later draw, and
//! a committed steal takes `i × victim energy` (sampled 3a4846f3... ->
//! 6f97de82..., gestation rate 0.0 5a9ed31a... -> 2a9c2834...; guard
//! 5cbdceed... -> 9d4e5755..., rate 0.0 5067bc4b... -> 23ff7d5e...).
//! Re-pinned by T27.F03 commit 4 (kind draws `0..4`, sink draws 39 / 108,
//! field draws `0..5`, sub-index widths) after two agreeing runs: the
//! sampled digests move (6f97de82... -> cc976227..., gestation rate 0.0
//! 2a9c2834... -> 82d14a4e...); both guard digests hold.
//! Re-pinned by T30.F06 pass 2 (text only): the action-log entry names its
//! `outcome` where `result` stood, and an exhausted victim, an empty gift and
//! a refused litter log `NothingToTake`, `NothingToGive` and `LitterTooSmall`
//! where `NoVictim`, `EnergyConstraints` and `EnergyConstraints` stood, which
//! moves the two sampled digests (cc976227... -> 5b792ac8..., gestation rate
//! 0.0 82d14a4e... -> 67dcf4ca...); mapping the log text back to the old
//! shape restores both old digests, and both guard digests hold. The
//! state-only sampled digests (log bytes excluded) are 4830c71f... /
//! 00a1b0bb... at 18342fef^ and after.
//! Re-pinned by T25.F11 commit 2 (text only): the genome JSON names
//! `bundles` and a membership's `bundle` where `groups` and `group` stood,
//! which moves the four sampled digests (5b792ac8... -> dd205579...,
//! gestation rate 0.0 67dcf4ca... -> d60fedee...; state-only 4830c71f...
//! -> 68592232..., 00a1b0bb... -> 70f49495...); mapping the genome text
//! back restores the old digests, and both guard digests hold.
//! Re-pinned by T25.F11 commit 3 after two agreeing runs: the four creation
//! operators replace `InputRef.Add`, recruitment and the four `Add*Group`
//! (Graph weight 78, InputRef 12) and every creation wires a whole field
//! set, which moves all six digests (sampled dd205579... -> cac92d5f...,
//! gestation rate 0.0 d60fedee... -> bb733cc1...; state-only 68592232... ->
//! 79a60101..., 70f49495... -> d78b8297...; guard 9d4e5755... ->
//! 3ff27565..., rate 0.0 23ff7d5e... -> 65256033...).
//! Re-pinned by T25.F12 commit 2 after two agreeing runs: the one learning
//! type (genome JSON `learning`, `policy`, `credits`, both bundle slots),
//! its catalog (Graph weight 78 -> 73), the target draw over edges and
//! slots and the bundle birth draws move all six digests (sampled cac92d5f...
//! -> 444fc05d..., gestation rate 0.0 bb733cc1... -> d4a4194f...; state-only
//! 79a60101... -> e204e0f6..., d78b8297... -> 6438de4f...; guard 3ff27565...
//! -> f13eb204..., rate 0.0 65256033... -> 9a01f495...).
//! Re-pinned by T29.F02 after two agreeing runs: the 85-unit founder's
//! carrying units, the rate 0.485 / 85, the body's own supply in place of
//! the per-birth body draws and the body in the genome JSON move all six
//! digests (sampled 444fc05d... -> 943668bb..., gestation rate 0.0
//! d4a4194f... -> 79719383...; state-only e204e0f6... -> 004d2cf5...,
//! 6438de4f... -> 61b4aaa4...; guard f13eb204... -> 88b1720b..., rate 0.0
//! 9a01f495... -> b7f3a9a6...).
//! Re-pinned by T29.F03 after two agreeing runs: the 87-unit founder's
//! carrying units, the rate 0.485 / 87, the two memory-mask genes' draws and
//! the masks in the genome JSON move all six digests (sampled 943668bb... ->
//! 9b7fc6aa..., gestation rate 0.0 79719383... -> 864fdf89...; state-only
//! 004d2cf5... -> a3f0b9d0..., 61b4aaa4... -> 289243c9...; guard 88b1720b...
//! -> a93c0b62..., rate 0.0 b7f3a9a6... -> 389c16e6...).
//! Re-pinned by T29.F04: the body default 0.1, the sweep's pick, moves the
//! two guard digests (a93c0b62... -> ec073f30..., rate 0.0 389c16e6... ->
//! 9529a631...); the sampled and state-only runs set both rates to 0.03 and
//! hold.
//! Re-pinned by T28.F01 commit 2 after two agreeing runs: kind draws
//! `0..6`, sink draws 57 / 128 and field draws `0..7` move five digests
//! (sampled 9b7fc6aa... -> c0980abf..., gestation rate 0.0 864fdf89... ->
//! 0bddea32...; state-only a3f0b9d0... -> 298e694a..., 289243c9... ->
//! 62519639...; guard rate 0.0 9529a631... -> 29fc2472...); the default
//! guard ec073f30... holds.
//! Re-pinned by T28.F01 commit 3 after two agreeing runs: bucket draws
//! `0..34` move all six digests (sampled c0980abf... -> 4962ec65...,
//! gestation rate 0.0 0bddea32... -> 6ce53442...; state-only 298e694a... ->
//! 7b9e08b4..., 62519639... -> ef6ac13c...; guard ec073f30... -> 42c8ec90...,
//! rate 0.0 29fc2472... -> 0f0050df...).
//! Re-pinned by T28.F02 commit 1: the action-log entry's `food_type` field
//! becomes `material`, so the two sampled digests, which hash the entries'
//! JSON, move (4962ec65... -> 6422d9a5..., gestation rate 0.0 6ce53442... ->
//! 9cfdd3bb...); serializing the old field shape reproduces both, and the
//! four state-only and guard digests hold.
//! Re-pinned by T27.F02 after two agreeing runs: the 136-sink catalog, the
//! 40-opcode draw and the 72-wide `NearbyCreature` family move five digests
//! (sampled 4962ec65... -> c187ae3b..., gestation rate 0.0 6ce53442... ->
//! e8cbada2...; state-only 7b9e08b4... -> 694ff5ee..., ef6ac13c... ->
//! 00db4fc6...; guard 42c8ec90... -> f6768f78...); the guard at rate 0.0
//! 0f0050df... holds.
//! Re-pinned on the rebase onto T28.F02 (`e7b50f368`) after two agreeing
//! runs: the action log's `material` field moves the two sampled digests
//! (c187ae3b... -> 07efa67a..., gestation rate 0.0 e8cbada2... ->
//! 5e5d22de...); the two state-only digests and both guards hold.
//! Re-pinned by T27.F04 after two agreeing runs: bucket draws `0..35` (the
//! `OwnSignals` bucket) move the two gestation-rate-0.0 digests (sampled
//! 5e5d22de... -> 31632c29..., state-only 00db4fc6... -> 14f002c4...); the
//! two default-rate digests and both guards hold.
//! Re-pinned by T31.F02 on the T27.F04 base after two agreeing runs: the
//! 34-operator Graph catalog at weight 77, the expectation-rate birth draw
//! and the reward law against the expectation on the energy-scaled bank
//! move all six digests (sampled 07efa67a... -> 81c9e46e..., gestation rate
//! 0.0 31632c29... -> ca396eb4...; state-only 694ff5ee... -> 440082b0...,
//! 14f002c4... -> d5085863...; guard 4f1ec37a... -> a8f66eb4..., rate 0.0
//! f23043e9... -> 31a4d840...).

use sha2::{Digest, Sha256};
use slotmap::Key;
use v3_core::config::{OrdinaryFoodTypeId, SimulationConfig};
use v3_core::contracts::Position;
use v3_core::simulation::{run_tick, seed_simulation};

#[test]
fn accounting_preserves_pre_feature_sampled_trajectories_and_actions() {
    assert_eq!(
        [
            sampled_trajectory_digest(None, true),
            sampled_trajectory_digest(Some(0.0), true),
            sampled_trajectory_digest(None, false),
            sampled_trajectory_digest(Some(0.0), false),
        ],
        [
            "81c9e46e83e1bdb79ee91fe966aaae6a5bf69898289fb37aa67e0d0b93b6106f",
            "ca396eb49f6a1c07ea2d06b3c0e948b5d502489773d9a0fbae812cea156e1464",
            "440082b0d7a1993cb909bc61e474464fa3cfe553d3c6b3ed22f2a8cec71eaed6",
            "d508586367120a8814464d2f64ce0c2c290dbbca309ac38f7ebfdc8816e63417",
        ]
    );
}

/// The sampled-trajectory digest at the default gestation rate or `rate`;
/// `with_log` false skips the action-log bytes and hashes the state alone.
fn sampled_trajectory_digest(gestation_rate: Option<f32>, with_log: bool) -> String {
    let mut hash = Sha256::new();
    for seed in [7, 19] {
        let mut config = SimulationConfig::default();
        if let Some(rate) = gestation_rate {
            config.energy.lifecycle.gestation_ticks_per_founder_genome = rate;
        }
        config.world.width = 24;
        config.world.height = 24;
        config.population.initial_creatures = 24;
        config.world.food.types[0].initial_coverage = 1.0;
        config.world.food.types[0].initial_density = 1.0;
        // About three requested events per founder birth, the retired
        // two-to-four-event fixture's exposure (T11.F20).
        config.mutation.per_unit_rate = 0.03;
        config.mutation.body_per_unit_rate = 0.03;
        let mut sim = seed_simulation(config, seed);
        for _ in 0..64 {
            run_tick(&mut sim, &mut None);
            hash.update(sim.tick.to_le_bytes());
            hash.update(sim.stats.reproduction_actions_spawned_total.to_le_bytes());
            for (id, creature) in &sim.creatures {
                hash.update(id.data().as_ffi().to_le_bytes());
                hash.update(
                    serde_json::to_vec(&(
                        creature.position,
                        creature.energy.to_bits(),
                        creature.age,
                        creature.generation,
                        creature.genome(),
                        creature.shared_memory.map(f32::to_bits),
                        creature.prev_shared_memory.map(f32::to_bits),
                        &creature.graph_runtime().node_state,
                        &creature.graph_runtime().node_outputs,
                        learned_rows(creature, |edge| edge.learned, true),
                        learned_rows(creature, |edge| edge.trace, false),
                    ))
                    .unwrap(),
                );
                if with_log {
                    if let Some(log) = sim.action_logs.get(id) {
                        hash.update(serde_json::to_vec(log.entries()).unwrap());
                    }
                }
            }
            for y in 0..24 {
                for x in 0..24 {
                    hash.update(
                        sim.world
                            .food_at_type(Position::new(x, y), OrdinaryFoodTypeId::default())
                            .to_bits()
                            .to_le_bytes(),
                    );
                }
            }
        }
        assert!(sim.stats.reproduction_actions_spawned_total > 0);
        assert!(sim.stats.mutation_events_applied_total > 0);
    }
    hex::encode(hash.finalize())
}

/// Applied-behavior guard: a mutation-on short run digested over positions,
/// energy bits, and ages only, with no genome bytes. T19.F03 held it through
/// the inert vote surface; T19.F04 moves it by construction (the founder's
/// actions now come from votes) and re-pins it after two agreeing runs;
/// T19.F05 re-pins both digests here for the 27-entry input-reference draw;
/// T33.F01 re-pins them for recovery drawn over the fertile set, since the
/// run recovers over a set one barren cell short of the grid; T31.F02
/// re-pins them for the 34-operator catalog, the expectation-rate birth draw
/// and the reward law against the expectation.
#[test]
fn mutation_on_applied_trajectory_guard_is_pinned() {
    assert_eq!(
        [applied_guard_digest(None), applied_guard_digest(Some(0.0))],
        [
            "a8f66eb4d88212ee4e1d857e76440ca1a1a6340ad7ad858beb8a2e465abcb529",
            "31a4d840ffccbbb66ac0f6c0f0b6bbef9e9cb32d24ec891d61392d869fa7099b",
        ]
    );
}

/// The applied-behavior guard digest at the default gestation rate or `rate`.
fn applied_guard_digest(gestation_rate: Option<f32>) -> String {
    let mut hash = Sha256::new();
    for seed in [7, 19] {
        let mut config = SimulationConfig::default();
        if let Some(rate) = gestation_rate {
            config.energy.lifecycle.gestation_ticks_per_founder_genome = rate;
        }
        config.world.width = 24;
        config.world.height = 24;
        config.population.initial_creatures = 24;
        config.world.food.types[0].initial_coverage = 1.0;
        config.world.food.types[0].initial_density = 1.0;
        let mut sim = seed_simulation(config, seed);
        for _ in 0..64 {
            run_tick(&mut sim, &mut None);
            hash.update(sim.tick.to_le_bytes());
            hash.update(sim.stats.reproduction_actions_spawned_total.to_le_bytes());
            hash.update(sim.stats.mutation_events_applied_total.to_le_bytes());
            for (id, creature) in &sim.creatures {
                hash.update(id.data().as_ffi().to_le_bytes());
                hash.update(creature.position.x.to_le_bytes());
                hash.update(creature.position.y.to_le_bytes());
                hash.update(creature.energy.to_bits().to_le_bytes());
                hash.update(creature.age.to_le_bytes());
            }
        }
        assert!(sim.stats.reproduction_actions_spawned_total > 0);
        assert!(sim.stats.mutation_events_applied_total > 0);
    }
    hex::encode(hash.finalize())
}

/// One row per mesh node of `read` over its initialized plastic edges in
/// canonical order, through the learned state's view (T25.F06): the learned
/// values or the traces. The learned row carries the initialized learned
/// scales after the edge items, in `BundleId` order (T25.F07). Empty for a
/// creature without a plastic edge, as the deleted storage serialized.
fn learned_rows(
    creature: &v3_core::creature::state::CreatureState,
    read: impl Fn(&v3_core::runtime::plasticity::LearnedEdge) -> Option<f32>,
    with_scales: bool,
) -> Vec<Vec<f32>> {
    let learned = creature.graph_runtime().learned();
    if !learned.has_learning() {
        return Vec::new();
    }
    (0..creature.genome().nodes().len())
        .map(|node| {
            let scales = learned
                .scales(node)
                .filter(|_| with_scales)
                .filter_map(|scale| scale.learned);
            learned
                .edges(node)
                .filter_map(|edge| read(&edge))
                .chain(scales)
                .collect()
        })
        .collect()
}
