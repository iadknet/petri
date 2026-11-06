//! Held signals end to end (T27.F02): a creature's committed `WriteSignal`
//! is held on it and read verbatim by its neighbour's `NearbyCreature` slot
//! from the next tick on, and held while unwritten; the writer senses the
//! same values through `OwnSignals` (T27.F04).

use super::super::{assemble_full_sensor_inputs, run_tick};
use super::support::{execute, make_sim_two_with_genomes, vm_raw_program_genome};
use crate::contracts::{
    nearby_idx, CreatureId, Direction, NodeId, WorldAction, SIGNAL_CHANNEL_COUNT,
};
use crate::genome::{BackendDef, CreatureGenome, NodeGenome, VmBackendDef, VmInstruction};
use crate::simulation::Simulation;

const CHANNEL: usize = 2;
const VALUE: f32 = -0.75;

/// A one-node VM genome that writes `VALUE` to signal `CHANNEL` on its
/// first tick only and votes for nothing: shared-memory slot 0 flags the
/// write done, and while it is set the program halts before the write.
fn writer() -> CreatureGenome {
    CreatureGenome::new(
        NodeId::new(0),
        vec![NodeGenome::new(
            NodeId::new(0),
            vec![],
            BackendDef::Vm(VmBackendDef {
                register_count: 2,
                constants: vec![VALUE, 1.0],
                program: vec![
                    VmInstruction::LoadSlotImm {
                        dst: 1,
                        slot_idx: 0,
                    },
                    // Unflagged: jump to the write at 3.
                    VmInstruction::JumpIfZero { cond: 1, offset: 1 },
                    VmInstruction::Halt,
                    VmInstruction::LoadConst {
                        dst: 0,
                        const_idx: 0,
                    },
                    VmInstruction::WriteSignal {
                        channel: CHANNEL as u8,
                        src: 0,
                    },
                    VmInstruction::LoadConst {
                        dst: 1,
                        const_idx: 1,
                    },
                    VmInstruction::StoreSlotImm {
                        slot_idx: 0,
                        src: 1,
                    },
                    VmInstruction::Halt,
                ],
            }),
            vec![],
        )],
        crate::creature::founder::default_founder_body(),
    )
}

/// The signal fields of `observer`'s first `NearbyCreature` slot, as its
/// sensors would read them at the start of the next tick.
fn seen_signals(sim: &Simulation, observer: CreatureId) -> [f32; SIGNAL_CHANNEL_COUNT] {
    let (_, snapshot) = assemble_full_sensor_inputs(sim, &[observer])
        .pop()
        .expect("the observer is alive");
    let slot = &snapshot.perception.nearby[..nearby_idx::FIELDS_PER_SLOT];
    assert_eq!(slot[nearby_idx::PRESENT], 1.0, "the writer fills slot 0");
    slot[nearby_idx::SIGNAL_0..=nearby_idx::SIGNAL_7]
        .try_into()
        .expect("eight signal fields")
}

#[test]
fn a_written_signal_is_read_by_the_neighbour_from_the_next_tick_and_held() {
    let (mut sim, writer_id, observer) =
        make_sim_two_with_genomes(100.0, 100.0, writer(), vm_raw_program_genome(vec![]));
    let mut expected = [0.0; SIGNAL_CHANNEL_COUNT];
    assert_eq!(seen_signals(&sim, observer), expected, "zero at birth");

    run_tick(&mut sim, &mut None);
    expected[CHANNEL] = VALUE;
    assert_eq!(sim.creatures[writer_id].signals(), expected);
    assert_eq!(seen_signals(&sim, observer), expected, "read at t + 1");
    assert_eq!(
        sim.creatures[observer].signals(),
        [0.0; SIGNAL_CHANNEL_COUNT],
        "an unwritten channel stays zero"
    );
    let mut writes = [0; SIGNAL_CHANNEL_COUNT];
    writes[CHANNEL] = 1;
    assert_eq!(sim.stats.signal_writes_by_channel, writes);

    // The writer skips its write from here on: the value is held unwritten.
    for tick in 2..=3 {
        run_tick(&mut sim, &mut None);
        assert_eq!(sim.creatures[writer_id].signals(), expected, "tick {tick}");
        assert_eq!(
            seen_signals(&sim, observer),
            expected,
            "held at tick {tick}"
        );
        assert_eq!(
            sim.stats.signal_writes_by_channel, writes,
            "no write at tick {tick}"
        );
    }
}

/// `id`'s own `OwnSignals` snapshot, as its sensors read it at the start
/// of the next tick.
fn own_signals(sim: &Simulation, id: CreatureId) -> [f32; SIGNAL_CHANNEL_COUNT] {
    let (_, snapshot) = assemble_full_sensor_inputs(sim, &[id])
        .pop()
        .expect("the creature is alive");
    snapshot.local.signals
}

/// T27.F04 invariant 4: a creature's `OwnSignals` at tick `t` is what its
/// neighbour's slot reads of it at `t`, a write in `t` is first read at
/// `t + 1`, and a child born in `t` reads zeros at `t + 1`.
#[test]
fn a_creature_senses_its_own_signals_as_its_neighbour_does_and_a_newborn_reads_zeros() {
    let (mut sim, writer_id, observer) =
        make_sim_two_with_genomes(100.0, 100.0, writer(), vm_raw_program_genome(vec![]));
    let mut expected = [0.0; SIGNAL_CHANNEL_COUNT];
    assert_eq!(own_signals(&sim, writer_id), expected, "zero at birth");
    assert_eq!(seen_signals(&sim, observer), expected);

    expected[CHANNEL] = VALUE;
    for tick in 1..=2 {
        run_tick(&mut sim, &mut None);
        assert_eq!(own_signals(&sim, writer_id), expected, "tick {tick}");
        assert_eq!(seen_signals(&sim, observer), own_signals(&sim, writer_id));
    }

    // The writer, holding its signal, bears a child: the child holds none.
    sim.config.energy.lifecycle.min_reproduce_age = 0;
    sim.config.energy.lifecycle.min_reproduce_energy = 0.0;
    sim.config.mutation.disable_supply();
    execute(
        &mut sim,
        writer_id,
        WorldAction::Reproduce {
            direction: Direction::S,
            energy_transfer_fraction: 0.5,
        },
    );
    let child = sim
        .creatures
        .keys()
        .find(|&id| id != writer_id && id != observer)
        .expect("the child was born");
    assert_eq!(
        own_signals(&sim, writer_id),
        expected,
        "the parent keeps it"
    );
    assert_eq!(
        own_signals(&sim, child),
        [0.0; SIGNAL_CHANNEL_COUNT],
        "newborn"
    );
}
