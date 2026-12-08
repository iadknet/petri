use super::*;
use crate::config::EnergyConfig;
use crate::contracts::votes::{
    ActionParamField, VoteSink, ACTION_PARAM_FIELD_COUNT, VOTE_SINK_COUNT,
};
use crate::contracts::SIGNAL_CHANNEL_COUNT;
use crate::genome::body::BodyGenome;
use crate::genome::body::{MemoryMasks, Phenotype};

// ── AddVote and WriteActionParam (T19.F04) ─────────────────────────────────

#[test]
fn add_vote_sums_into_the_staged_contribution_and_never_touches_the_queue() {
    let (_, _, mut side) = run_vm(
        vec![
            VmInstruction::LoadConst {
                dst: 0,
                const_idx: 0,
            },
            VmInstruction::AddVote {
                sink: VoteSink::Eat.index() as u8,
                src: 0,
            },
            VmInstruction::AddVote {
                sink: VoteSink::Eat.index() as u8,
                src: 0,
            },
            // Past the catalog: writes nothing.
            VmInstruction::AddVote {
                sink: VOTE_SINK_COUNT as u8,
                src: 0,
            },
            VmInstruction::Halt,
        ],
        1,
        vec![1.5],
        &[],
        zeroed_upstream(),
        100.0,
    );
    assert!(side.action_queue.is_empty());
    let committed = side.commit_vote_contribution(0);
    assert_eq!(committed[VoteSink::Eat.index()], 3.0);
    assert_eq!(committed.iter().filter(|v| **v != 0.0).count(), 1);
}

/// Run `LoadConst r0 ← constants[0]; WriteActionParam { field_idx, r0 }; Halt`.
fn run_single_param_write(field_idx: u8, value: f32) -> (f32, MeshSideOutputs) {
    // Nominal opcode costs, so the charge is visible at this energy scale.
    let costed = RuntimeConfig {
        vm: crate::config::VmRuntimeConfig {
            opcode_cost_multiplier: 1.0,
            step_ramp_cost: 0.0,
            ..crate::config::VmRuntimeConfig::default()
        },
        ..config()
    };
    let (_, energy, side) = run_vm_with_config(
        vec![
            VmInstruction::LoadConst {
                dst: 0,
                const_idx: 0,
            },
            VmInstruction::WriteActionParam { field_idx, src: 0 },
            VmInstruction::Halt,
        ],
        1,
        vec![value],
        &[],
        zeroed_upstream(),
        100.0,
        costed,
    );
    (energy, side)
}

/// T11.F27: field `i` writes surface cell `i`, the `ActionParamField::ALL`
/// position.
#[test]
fn write_action_param_field_i_writes_surface_cell_i() {
    for field in ActionParamField::ALL {
        let (_, side) = run_single_param_write(field.index() as u8, 7.0);
        let mut expected = [0.0f32; ACTION_PARAM_FIELD_COUNT];
        expected[field.index()] = 7.0;
        assert_eq!(side.surfaces.action_params, expected, "{field:?}");
    }
}

/// T11.F27: a field index at or above the catalog count writes nothing and
/// pays the same opcode charge as a valid write.
#[test]
fn write_action_param_ignores_and_charges_an_invalid_field() {
    let (valid_energy, _) = run_single_param_write(0, 7.0);
    for field_idx in [ACTION_PARAM_FIELD_COUNT as u8, 8, u8::MAX] {
        let (energy, side) = run_single_param_write(field_idx, 7.0);
        assert_eq!(side.surfaces.action_params, [0.0; ACTION_PARAM_FIELD_COUNT]);
        assert_eq!(
            energy.to_bits(),
            valid_energy.to_bits(),
            "field {field_idx}"
        );
        assert!(energy < 100.0);
    }
}

#[test]
fn write_action_param_overwrites_and_ignores_an_invalid_field() {
    use crate::contracts::votes::{ActionParamField, ACTION_PARAM_FIELD_COUNT};
    const REPRODUCE: u8 = ActionParamField::ReproduceTransferFraction.index() as u8;
    let (_, _, side) = run_vm(
        vec![
            VmInstruction::LoadConst {
                dst: 0,
                const_idx: 0,
            },
            VmInstruction::WriteActionParam {
                field_idx: REPRODUCE,
                src: 0,
            },
            VmInstruction::LoadConst {
                dst: 0,
                const_idx: 1,
            },
            VmInstruction::WriteActionParam {
                field_idx: REPRODUCE,
                src: 0,
            },
            VmInstruction::WriteActionParam {
                field_idx: ACTION_PARAM_FIELD_COUNT as u8,
                src: 0,
            },
            VmInstruction::WriteActionParam {
                field_idx: 255,
                src: 0,
            },
            VmInstruction::Halt,
        ],
        1,
        vec![7.0, -2.0],
        &[],
        zeroed_upstream(),
        100.0,
    );
    let mut expected = [0.0; ACTION_PARAM_FIELD_COUNT];
    expected[usize::from(REPRODUCE)] = -2.0;
    assert_eq!(side.surfaces.action_params, expected);
}

// ── ReadInput opcode ──────────────────────────────────────────────────────

#[test]
fn read_input_upstream_slot() {
    use crate::contracts::InputReference;
    let input_refs = vec![InputReference::UpstreamSlot(0)];
    let mut upstream = zeroed_upstream();
    upstream[0] = 42.0;
    let program = vec![
        VmInstruction::ReadInput {
            dst: 0,
            ref_idx: 0,
            sub_idx: 0,
        },
        VmInstruction::WriteInternalPayload {
            slot_idx: 0,
            src: 0,
        },
        VmInstruction::Halt,
    ];
    let def = VmBackendDef {
        register_count: 1,
        constants: vec![],
        program,
    };
    let ss = empty_sensor_snapshot();
    let mut e = 100.0;
    let mut mem = [0.0f32; 16];
    let prev_mem = [0.0f32; 16];
    let cfg = config();
    let mut side_outputs = MeshSideOutputs::new(cfg.max_actions_per_turn);
    let r = execute_vm_node(
        &def,
        &input_refs,
        DispatchCtx {
            sensors: &ss,
            config: &cfg,
            upstream_slots: &upstream,
            prev_shared_memory: &prev_mem,
            energy_consumed: 0.0,
            energy: &mut e,
            shared_memory: &mut mem,
            side_outputs: &mut side_outputs,
        },
    );
    assert!((r.output_slots[0] - 42.0).abs() < 1e-6);
}

#[test]
fn read_input_out_of_range_yields_zero() {
    let program = vec![
        VmInstruction::ReadInput {
            dst: 0,
            ref_idx: 5,
            sub_idx: 0,
        }, // no input_refs at all
        VmInstruction::WriteInternalPayload {
            slot_idx: 0,
            src: 0,
        },
        VmInstruction::Halt,
    ];
    let (r, _, _aq) = run_vm(program, 1, vec![], &[], zeroed_upstream(), 100.0);
    assert_eq!(r.output_slots[0], 0.0);
}

// ── Payload and routing ───────────────────────────────────────────────────

#[test]
fn payload_initialized_from_upstream_slots() {
    let mut upstream = zeroed_upstream();
    upstream[3] = 7.7;
    let program = vec![VmInstruction::Halt];
    let (r, _, _aq) = run_vm(program, 1, vec![], &[], upstream, 100.0);
    assert!((r.output_slots[3] - 7.7).abs() < 1e-6);
}

#[test]
fn write_internal_payload_updates_slot() {
    let program = vec![
        VmInstruction::LoadConst {
            dst: 0,
            const_idx: 0,
        },
        VmInstruction::WriteInternalPayload {
            slot_idx: 5,
            src: 0,
        },
        VmInstruction::Halt,
    ];
    let (r, _, _aq) = run_vm(program, 1, vec![3.5], &[], zeroed_upstream(), 100.0);
    assert!((r.output_slots[5] - 3.5).abs() < 1e-4);
}

#[test]
fn write_internal_payload_invalid_slot_ignored() {
    let program = vec![
        VmInstruction::LoadConst {
            dst: 0,
            const_idx: 0,
        },
        VmInstruction::WriteInternalPayload {
            slot_idx: OUTPUT_SLOT_COUNT as u8,
            src: 0,
        }, // ignored
        VmInstruction::Halt,
    ];
    let (r, _, _aq) = run_vm(program, 1, vec![99.0], &[], zeroed_upstream(), 100.0);
    for s in r.output_slots {
        assert_eq!(s, 0.0);
    }
}

#[test]
fn write_route_gate_sets_slot_zero() {
    let program = vec![
        VmInstruction::LoadConst {
            dst: 0,
            const_idx: 0,
        }, // r0 = 2.0
        VmInstruction::WriteRouteGate { slot: 0, src: 0 },
        VmInstruction::Halt,
    ];
    let (r, _, _aq) = run_vm(program, 1, vec![2.0], &[], zeroed_upstream(), 100.0);
    assert!((r.route_gates.scores[0] - 2.0).abs() < 1e-6);
}

#[test]
fn vm_write_route_gate_sets_slot_score() {
    // Build a VM program:
    // LoadConst { dst: 0, const_idx: 0 }  // r0 = 7.5
    // WriteRouteGate { slot: 3, src: 0 }  // gate[3] = 7.5
    // Halt
    let program = vec![
        VmInstruction::LoadConst {
            dst: 0,
            const_idx: 0,
        },
        VmInstruction::WriteRouteGate { slot: 3, src: 0 },
        VmInstruction::Halt,
    ];
    let (r, _, _) = run_vm(program, 1, vec![7.5], &[], zeroed_upstream(), 100.0);
    assert!(
        (r.route_gates.scores[3] - 7.5).abs() < 1e-6,
        "gate slot 3 should be 7.5, got {}",
        r.route_gates.scores[3]
    );
    // All other slots remain 0.0
    for (i, &score) in r.route_gates.scores.iter().enumerate() {
        if i != 3 {
            assert_eq!(score, 0.0, "gate slot {i} should be 0.0, got {score}");
        }
    }
}

#[test]
fn vm_write_route_gate_invalid_slot_is_noop() {
    // WriteRouteGate { slot: 255, src: 0 } — out of range, should be a no-op
    let program = vec![
        VmInstruction::LoadConst {
            dst: 0,
            const_idx: 0,
        },
        VmInstruction::WriteRouteGate { slot: 255, src: 0 },
        VmInstruction::Halt,
    ];
    let (r, _, _) = run_vm(program, 1, vec![42.0], &[], zeroed_upstream(), 100.0);
    // All gate scores remain 0.0
    for (i, &score) in r.route_gates.scores.iter().enumerate() {
        assert_eq!(score, 0.0, "gate slot {i} should be 0.0, got {score}");
    }
}

// ── Memory opcodes ────────────────────────────────────────────────────────

#[test]
fn store_and_load_slot() {
    let def = VmBackendDef {
        register_count: 2,
        constants: vec![42.0],
        program: vec![
            VmInstruction::LoadConst {
                dst: 0,
                const_idx: 0,
            }, // r0 = 42.0 (value)
            VmInstruction::LoadConst {
                dst: 1,
                const_idx: 0,
            }, // r1 = 42.0 (slot address, wraps to 42%16=10)
            VmInstruction::StoreSlot {
                slot_reg: 1,
                src: 0,
            }, // mem[10] = 42.0
            VmInstruction::LoadSlot {
                dst: 0,
                slot_reg: 1,
            }, // r0 = mem[10]
            VmInstruction::WriteInternalPayload {
                slot_idx: 0,
                src: 0,
            },
            VmInstruction::Halt,
        ],
    };
    let ss = empty_sensor_snapshot();
    let mut e = 100.0;
    let mut mem = [0.0f32; 16];
    let prev_mem = [0.0f32; 16];
    let cfg = config();
    let mut side_outputs = MeshSideOutputs::new(cfg.max_actions_per_turn);
    let r = execute_vm_node(
        &def,
        &[],
        DispatchCtx {
            sensors: &ss,
            config: &cfg,
            upstream_slots: &zeroed_upstream(),
            prev_shared_memory: &prev_mem,
            energy_consumed: 0.0,
            energy: &mut e,
            shared_memory: &mut mem,
            side_outputs: &mut side_outputs,
        },
    );
    assert!((r.output_slots[0] - 42.0).abs() < 1e-6);
    assert!((mem[10] - 42.0).abs() < f32::EPSILON); // memory committed
}

#[test]
fn store_and_load_slot_imm() {
    let def = VmBackendDef {
        register_count: 1,
        constants: vec![77.0],
        program: vec![
            VmInstruction::LoadConst {
                dst: 0,
                const_idx: 0,
            }, // r0 = 77.0
            VmInstruction::StoreSlotImm {
                slot_idx: 4,
                src: 0,
            }, // mem[4] = 77.0
            VmInstruction::LoadSlotImm {
                dst: 0,
                slot_idx: 4,
            }, // r0 = mem[4]
            VmInstruction::WriteInternalPayload {
                slot_idx: 0,
                src: 0,
            },
            VmInstruction::Halt,
        ],
    };
    let ss = empty_sensor_snapshot();
    let mut e = 100.0;
    let mut mem = [0.0f32; 16];
    let prev_mem = [0.0f32; 16];
    let cfg = config();
    let mut side_outputs = MeshSideOutputs::new(cfg.max_actions_per_turn);
    let r = execute_vm_node(
        &def,
        &[],
        DispatchCtx {
            sensors: &ss,
            config: &cfg,
            upstream_slots: &zeroed_upstream(),
            prev_shared_memory: &prev_mem,
            energy_consumed: 0.0,
            energy: &mut e,
            shared_memory: &mut mem,
            side_outputs: &mut side_outputs,
        },
    );
    assert!((r.output_slots[0] - 77.0).abs() < 1e-6);
    assert!((mem[4] - 77.0).abs() < f32::EPSILON);
}

#[test]
fn slot_address_wraps_via_rem_euclid() {
    let def = VmBackendDef {
        register_count: 2,
        constants: vec![1024.0, 55.0],
        program: vec![
            VmInstruction::LoadConst {
                dst: 0,
                const_idx: 0,
            }, // r0 = 1024 (addr, wraps to 1024%16=0)
            VmInstruction::LoadConst {
                dst: 1,
                const_idx: 1,
            }, // r1 = 55.0 (val)
            VmInstruction::StoreSlot {
                slot_reg: 0,
                src: 1,
            }, // mem[0] = 55.0
            VmInstruction::LoadSlot {
                dst: 0,
                slot_reg: 0,
            }, // r0 = mem[0]
            VmInstruction::WriteInternalPayload {
                slot_idx: 0,
                src: 0,
            },
            VmInstruction::Halt,
        ],
    };
    let ss = empty_sensor_snapshot();
    let mut e = 100.0;
    let mut mem = [0.0f32; 16];
    let prev_mem = [0.0f32; 16];
    let cfg = config();
    let mut side_outputs = MeshSideOutputs::new(cfg.max_actions_per_turn);
    let r = execute_vm_node(
        &def,
        &[],
        DispatchCtx {
            sensors: &ss,
            config: &cfg,
            upstream_slots: &zeroed_upstream(),
            prev_shared_memory: &prev_mem,
            energy_consumed: 0.0,
            energy: &mut e,
            shared_memory: &mut mem,
            side_outputs: &mut side_outputs,
        },
    );
    assert!((r.output_slots[0] - 55.0).abs() < 1e-6);
}

// ── Integration: full input resolution pipeline ────────────────────────

#[test]
fn vm_eats_when_food_here() {
    use crate::config::{SimulationConfig, WorldEdgeMode};
    use crate::contracts::{CreatureId, NodeId, Position, WorldInputKey};
    use crate::genome::{BackendDef, CreatureGenome, NodeGenome, VmBackendDef, VmInstruction};
    use crate::kernel::WorldState;
    use crate::sensors::perception::{PerceptionSnapshot, SensorSnapshot};
    use crate::sensors::static_inputs::assemble_static_inputs;
    use crate::sensors::typed_food::assemble_typed_food_local_snapshot;
    use rand::rngs::SmallRng;
    use rand::SeedableRng;
    use slotmap::SlotMap;

    // Build a world with food everywhere
    let mut world = WorldState::new(5, 5, WorldEdgeMode::Wrap);
    let mut food_cfg = SimulationConfig::default().world.food;
    food_cfg.types[0].initial_coverage = 1.0;
    food_cfg.types[0].initial_density = 1.0;
    world.reconfigure_food(food_cfg);
    let mut rng = SmallRng::seed_from_u64(42);
    world.seed_food(&mut rng);

    let pos = Position::new(1, 1);
    let mut sm: SlotMap<CreatureId, ()> = SlotMap::with_key();
    let id = sm.insert(());

    // Single-node VM: read food_here into r0, compare > 0, jump-if-zero past Eat, else Eat
    let input_refs = vec![InputReference::World(WorldInputKey::FoodHere {
        type_idx: crate::config::OrdinaryFoodTypeId::default(),
    })];
    let genome = CreatureGenome::new(
        NodeId::new(0),
        vec![NodeGenome::new(
            NodeId::new(0),
            input_refs.clone(),
            BackendDef::Vm(VmBackendDef {
                register_count: 2,
                constants: vec![],
                program: vec![
                    VmInstruction::ReadInput {
                        dst: 0,
                        ref_idx: 0,
                        sub_idx: 0,
                    }, // r0 = food_here
                    // r1 is 0.0; compare r0 > r1
                    VmInstruction::CmpGt { dst: 0, a: 0, b: 1 }, // r0 = (food > 0)?
                    VmInstruction::JumpIfZero { cond: 0, offset: 2 }, // skip Eat if no food
                    VmInstruction::AddVote { sink: 0, src: 0 },  // Eat
                    VmInstruction::Halt,
                    VmInstruction::Noop, // NoOp fallback
                    VmInstruction::Halt,
                ],
            }),
            vec![],
        )],
        crate::creature::founder::default_founder_body(),
    );
    let creature = crate::creature::birth::Zygote::founder(
        genome.with_body(BodyGenome::new(
            Phenotype::new([0; 6], 0, [true; 6]).expect("an in-range active channel"),
            0,
            200.0,
            0.2,
            0.2,
            MemoryMasks::FOUNDER,
        )),
        0,
    )
    .born_at(id, pos, 30.0);

    let local = assemble_static_inputs(
        &world,
        &creature.sensed_body(&EnergyConfig::default().capacity),
        &EnergyConfig::default(),
    );
    // food_here should be > 0.0
    assert!(local.food_here > 0.0);
    let ss = SensorSnapshot {
        world_reads: Default::default(),
        local,
        typed_local_food: assemble_typed_food_local_snapshot(&world, creature.position),
        perception: PerceptionSnapshot::zeroed(1),
    };

    // One tick of the pass loop: a vote of 1.0 commits once.
    let mut energy = creature.energy;
    let actions = crate::runtime::mesh::execute_creature_mesh(
        creature.genome(),
        &ss,
        &mut energy,
        &mut [0.0f32; 16],
        &[0.0f32; 16],
        &mut crate::runtime::state::GraphRuntimeState::for_genome(
            creature.genome(),
            &crate::genome::learning::Seeds::default(),
        ),
        &config(),
        crate::contracts::Direction::N,
    )
    .actions;
    assert_eq!(
        actions.first(),
        Some(&crate::contracts::WorldAction::eat(
            crate::config::OrdinaryFoodTypeId::default()
        )),
        "Expected Eat when food is present"
    );
}

#[test]
fn vm_noop_when_no_food() {
    use crate::config::WorldEdgeMode;
    use crate::contracts::{CreatureId, NodeId, Position, WorldInputKey};
    use crate::genome::{BackendDef, CreatureGenome, NodeGenome, VmBackendDef, VmInstruction};
    use crate::kernel::WorldState;
    use crate::sensors::perception::{PerceptionSnapshot, SensorSnapshot};
    use crate::sensors::static_inputs::assemble_static_inputs;
    use crate::sensors::typed_food::assemble_typed_food_local_snapshot;
    use slotmap::SlotMap;

    // World with no food
    let world = WorldState::new(5, 5, WorldEdgeMode::Wrap);
    let pos = Position::new(2, 2);
    let mut sm: SlotMap<CreatureId, ()> = SlotMap::with_key();
    let id = sm.insert(());

    let input_refs = vec![InputReference::World(WorldInputKey::FoodHere {
        type_idx: crate::config::OrdinaryFoodTypeId::default(),
    })];
    let genome = CreatureGenome::new(
        NodeId::new(0),
        vec![NodeGenome::new(
            NodeId::new(0),
            input_refs.clone(),
            BackendDef::Vm(VmBackendDef {
                register_count: 2,
                constants: vec![],
                program: vec![
                    VmInstruction::ReadInput {
                        dst: 0,
                        ref_idx: 0,
                        sub_idx: 0,
                    }, // r0 = food_here = 0
                    VmInstruction::CmpGt { dst: 0, a: 0, b: 1 }, // r0 = (0 > 0) = 0
                    VmInstruction::JumpIfZero { cond: 0, offset: 2 }, // fires → skip Eat
                    VmInstruction::AddVote { sink: 0, src: 0 },  // Eat (skipped)
                    VmInstruction::Halt,
                    VmInstruction::Noop, // NoOp fallback
                    VmInstruction::Halt,
                ],
            }),
            vec![],
        )],
        crate::creature::founder::default_founder_body(),
    );
    let creature = crate::creature::birth::Zygote::founder(
        genome.with_body(BodyGenome::new(
            Phenotype::new([0; 6], 0, [true; 6]).expect("an in-range active channel"),
            0,
            200.0,
            0.2,
            0.2,
            MemoryMasks::FOUNDER,
        )),
        0,
    )
    .born_at(id, pos, 30.0);
    let local = assemble_static_inputs(
        &world,
        &creature.sensed_body(&EnergyConfig::default().capacity),
        &EnergyConfig::default(),
    );
    assert_eq!(local.food_here, 0.0);
    let ss = SensorSnapshot {
        world_reads: Default::default(),
        local,
        typed_local_food: assemble_typed_food_local_snapshot(&world, creature.position),
        perception: PerceptionSnapshot::zeroed(1),
    };

    // One tick of the pass loop: a vote of 1.0 commits once.
    let mut energy = 30.0;
    let actions = crate::runtime::mesh::execute_creature_mesh(
        creature.genome(),
        &ss,
        &mut energy,
        &mut [0.0f32; 16],
        &[0.0f32; 16],
        &mut crate::runtime::state::GraphRuntimeState::for_genome(
            creature.genome(),
            &crate::genome::learning::Seeds::default(),
        ),
        &config(),
        crate::contracts::Direction::N,
    )
    .actions;
    assert_eq!(
        actions.first(),
        Some(&crate::contracts::WorldAction::NoOp),
        "Expected NoOp when no food"
    );
}

// ── WriteSignal (T27.F02) ───────────────────────────────────────────────────

/// `LoadConst r0 <- value; WriteSignal { channel, r0 }; Halt` on `energy`
/// at nominal opcode costs.
fn run_signal_write(channel: u8, value: f32, energy: f32) -> (NodeResult, MeshSideOutputs) {
    let costed = RuntimeConfig {
        vm: crate::config::VmRuntimeConfig {
            opcode_cost_multiplier: 1.0,
            step_ramp_cost: 0.0,
            ..crate::config::VmRuntimeConfig::default()
        },
        ..config()
    };
    let (result, _, side) = run_vm_with_config(
        vec![
            VmInstruction::LoadConst {
                dst: 0,
                const_idx: 0,
            },
            VmInstruction::WriteSignal { channel, src: 0 },
            VmInstruction::Halt,
        ],
        1,
        vec![value],
        &[],
        zeroed_upstream(),
        energy,
        costed,
    );
    (result, side)
}

/// A committed `WriteSignal` writes the sanitized register to channel
/// `channel % 8`, the channel `VmInstruction::signal_channel` names, and
/// leaves every other channel unwritten.
#[test]
fn write_signal_commits_the_sanitized_value_to_its_wrapped_channel() {
    for (channel, value, expected_channel, expected) in [
        (3u8, 0.75f32, 3usize, 0.75f32),
        (11, -2.0, 3, -2.0),
        (u8::MAX, f32::INFINITY, 7, 1_000_000_000.0),
        (0, f32::NAN, 0, 0.0),
    ] {
        let (result, side) = run_signal_write(channel, value, 100.0);
        assert!(!result.energy_exhausted);
        assert_eq!(
            VmInstruction::WriteSignal { channel, src: 0 }.signal_channel(),
            Some(expected_channel),
            "the read API names the channel the VM writes"
        );
        let mut written = [None; SIGNAL_CHANNEL_COUNT];
        written[expected_channel] = Some(expected);
        assert_eq!(side.surfaces.signals, written, "channel {channel}");
    }
}

/// A dispatch that exhausts its energy discards its signal writes, as it
/// discards its memory writes: `LoadConst` (0.08), `WriteSignal` (0.12) and
/// `Halt` (0.05) commit on 0.3, and on 0.22 the write executes and stages
/// its value, `Halt` exhausts, and the staged write is lost.
#[test]
fn an_exhausted_dispatch_discards_its_signal_writes() {
    let (committed, side) = run_signal_write(2, 1.0, 0.3);
    assert!(!committed.energy_exhausted);
    assert_eq!(side.surfaces.signals[2], Some(1.0));
    let (exhausted, side) = run_signal_write(2, 1.0, 0.22);
    assert!(exhausted.energy_exhausted);
    assert_eq!(side.work_counters.vm_steps, 2, "the write executed");
    assert_eq!(side.surfaces.signals, [None; SIGNAL_CHANNEL_COUNT]);
}

/// A later committed dispatch's write to a channel replaces an earlier one,
/// and a channel it does not write keeps the earlier value.
#[test]
fn the_latest_committed_signal_write_wins() {
    let def = |channel: u8, value: f32| VmBackendDef {
        register_count: 1,
        constants: vec![value],
        program: vec![
            VmInstruction::LoadConst {
                dst: 0,
                const_idx: 0,
            },
            VmInstruction::WriteSignal { channel, src: 0 },
            VmInstruction::Halt,
        ],
    };
    let ss = empty_sensor_snapshot();
    let cfg = config();
    let mut side = MeshSideOutputs::new(cfg.max_actions_per_turn);
    let (mut energy, mut mem, prev) = (100.0, [0.0f32; 16], [0.0f32; 16]);
    for (channel, value) in [(1, 0.5), (4, 2.0), (1, -0.25)] {
        let _ = execute_vm_node(
            &def(channel, value),
            &[],
            DispatchCtx {
                sensors: &ss,
                config: &cfg,
                upstream_slots: &zeroed_upstream(),
                prev_shared_memory: &prev,
                energy_consumed: 0.0,
                energy: &mut energy,
                shared_memory: &mut mem,
                side_outputs: &mut side,
            },
        );
    }
    let mut expected = [None; SIGNAL_CHANNEL_COUNT];
    expected[1] = Some(-0.25);
    expected[4] = Some(2.0);
    assert_eq!(side.surfaces.signals, expected);
}

/// `WriteSignal` costs `StoreSlotImm`'s 0.12.
#[test]
fn write_signal_costs_what_store_slot_imm_costs() {
    let signal = opcode_base_cost(&VmInstruction::WriteSignal { channel: 0, src: 0 });
    let store = opcode_base_cost(&VmInstruction::StoreSlotImm {
        slot_idx: 0,
        src: 0,
    });
    assert_eq!(signal.to_bits(), store.to_bits());
    assert_eq!(signal, 0.12);
}
