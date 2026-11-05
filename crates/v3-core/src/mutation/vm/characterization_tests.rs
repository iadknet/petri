//! Draw characterization of the VM field walk and the slot operators
//! (T30.F21 invariant 6): for every opcode, the instruction
//! `mutate_one_instruction_field` produces and the generator's next draw
//! after it, and for the slot operators the program they produce and the next
//! draw, pinned per opcode over fixed seeds of two generators. Written and
//! passing on the code before the walk was derived from the instruction
//! declaration; a moved pin is a draw-stream change, never a re-pin.

use super::test_support::single_vm_node_genome;
use super::*;
use crate::genome::vm_isa::strategies::vm_opcode_strategies;
use crate::genome::{VmInstruction, VM_OPCODE_COUNT};
use crate::neighborhood::recruitment::json_sha256;
use proptest::strategy::{Strategy, ValueTree};
use proptest::test_runner::TestRunner;
use rand::rngs::{SmallRng, StdRng};
use rand::{RngCore, SeedableRng};
use std::collections::HashSet;
use std::mem::Discriminant;

const SEEDS: std::ops::Range<u64> = 0..8;

/// One instruction of every opcode, its `u8` operands drawn from `b` in field
/// order, its `u16` operands from `w` and its jump offset `offset`.
fn every_opcode(b: [u8; 4], w: [u16; 2], offset: i32) -> Vec<VmInstruction> {
    use VmInstruction::*;
    let [p, q, r, s] = b;
    vec![
        Noop,
        LoadConst {
            dst: p,
            const_idx: q,
        },
        Move { dst: p, src: q },
        Add { dst: p, a: q, b: r },
        Sub { dst: p, a: q, b: r },
        Mul { dst: p, a: q, b: r },
        Div { dst: p, a: q, b: r },
        Min { dst: p, a: q, b: r },
        Max { dst: p, a: q, b: r },
        Abs { dst: p, src: q },
        Neg { dst: p, src: q },
        Clamp01 { dst: p, src: q },
        CmpGt { dst: p, a: q, b: r },
        CmpLt { dst: p, a: q, b: r },
        CmpEq {
            dst: p,
            a: q,
            b: r,
            eps: s,
        },
        And { dst: p, a: q, b: r },
        Or { dst: p, a: q, b: r },
        Not { dst: p, src: q },
        ToI32 { dst: p, src: q },
        ToU8 { dst: p, src: q },
        ToBool { dst: p, src: q },
        JumpIfZero { cond: p, offset },
        Jump { offset },
        ReadInput {
            dst: p,
            ref_idx: w[0],
            sub_idx: w[1],
        },
        WriteInternalPayload {
            slot_idx: p,
            src: q,
        },
        WriteActionParam {
            field_idx: p,
            src: q,
        },
        AddVote { sink: p, src: q },
        WriteSignal { channel: p, src: q },
        WriteRouteGate { slot: p, src: q },
        ReadActionQueueLength { dst: p },
        ReadActionQueueType {
            index_src: p,
            dst: q,
        },
        ReadActionQueueParam {
            index_src: p,
            param_slot: q,
            dst: r,
        },
        SetPriorityBid { src: p },
        Halt,
        LoadSlot {
            dst: p,
            slot_reg: q,
        },
        StoreSlot {
            slot_reg: p,
            src: q,
        },
        LoadSlotImm {
            dst: p,
            slot_idx: q,
        },
        StoreSlotImm {
            slot_idx: p,
            src: q,
        },
        LoadSlotPrev {
            dst: p,
            slot_idx: q,
        },
        ClearSlot { slot_idx: p },
    ]
}

/// The fixtures: mid-range operands (every nudge draws its direction) and the
/// bounds (every nudge is forced and draws nothing).
fn fixtures() -> [Vec<VmInstruction>; 3] {
    [
        every_opcode([3, 5, 7, 9], [11, 13], -2),
        every_opcode([0, 0, 0, 0], [0, 0], i32::MIN),
        every_opcode([u8::MAX; 4], [u16::MAX; 2], i32::MAX),
    ]
}

fn opcode_name(instruction: &VmInstruction) -> String {
    let debug = format!("{instruction:?}");
    debug
        .split([' ', '{'])
        .next()
        .expect("a Debug string has a first word")
        .to_owned()
}

fn field_walk_records<R: RngCore + SeedableRng>(
    instruction: &VmInstruction,
) -> Vec<(VmInstruction, bool, u64)> {
    SEEDS
        .map(|seed| {
            let mut rng = R::seed_from_u64(seed);
            let mut mutated = *instruction;
            let changed = mutate_one_instruction_field(&mut mutated, &mut rng);
            (mutated, changed, rng.next_u64())
        })
        .collect()
}

/// Per opcode: a digest of the field walk's output and next draw under both
/// generators and every fixture, beside `has_mutable_field` and
/// `is_slot_instruction`.
fn field_walk_pins() -> Vec<String> {
    let fixtures = fixtures();
    (0..fixtures[0].len())
        .map(|op| {
            let records: Vec<_> = fixtures
                .iter()
                .map(|fixture| {
                    let instruction = &fixture[op];
                    (
                        has_mutable_field(instruction),
                        is_slot_instruction(instruction),
                        field_walk_records::<SmallRng>(instruction),
                        field_walk_records::<StdRng>(instruction),
                    )
                })
                .collect();
            format!(
                "{} {}",
                opcode_name(&fixtures[0][op]),
                &json_sha256(&records)[..16]
            )
        })
        .collect()
}

type SlotOperator = fn(&mut CreatureGenome, usize, &mut SmallRng) -> Result<(), MutationSkipReason>;
type StdSlotOperator =
    fn(&mut CreatureGenome, usize, &mut StdRng) -> Result<(), MutationSkipReason>;

/// Every opcode, with the six slot opcodes' immediate slots paired (3 and 5
/// each carry a load and a store, 9 only a store).
fn slot_program() -> Vec<VmInstruction> {
    let mut program = every_opcode([3, 5, 7, 9], [11, 13], -2);
    program.extend([
        VmInstruction::StoreSlotImm {
            slot_idx: 5,
            src: 1,
        },
        VmInstruction::ClearSlot { slot_idx: 3 },
        VmInstruction::LoadSlotPrev {
            dst: 2,
            slot_idx: 3,
        },
        VmInstruction::StoreSlotImm {
            slot_idx: 9,
            src: 0,
        },
    ]);
    program
}

fn slot_records<R: RngCore + SeedableRng>(
    program: &[VmInstruction],
    operator: fn(&mut CreatureGenome, usize, &mut R) -> Result<(), MutationSkipReason>,
) -> Vec<(Vec<VmInstruction>, bool, u64)> {
    SEEDS
        .map(|seed| {
            let mut genome = single_vm_node_genome(4, program.to_vec());
            let mut rng = R::seed_from_u64(seed);
            let applied = operator(&mut genome, 0, &mut rng).is_ok();
            let BackendDef::Vm(vm) = genome.nodes()[0].backend_def() else {
                unreachable!("the slot genome is a VM node");
            };
            (vm.program.clone(), applied, rng.next_u64())
        })
        .collect()
}

/// The opcodes of `instructions`, asserting each appears once.
fn unique_opcodes(instructions: &[VmInstruction]) -> HashSet<Discriminant<VmInstruction>> {
    let opcodes: HashSet<_> = instructions.iter().map(std::mem::discriminant).collect();
    assert_eq!(opcodes.len(), instructions.len(), "an opcode repeats");
    opcodes
}

#[test]
fn every_fixture_covers_each_opcode_once() {
    let mut runner = TestRunner::deterministic();
    let strategy_instructions: Vec<VmInstruction> = vm_opcode_strategies()
        .iter()
        .map(|strategy| {
            strategy
                .new_tree(&mut runner)
                .expect("an opcode strategy draws")
                .current()
        })
        .collect();
    let catalog = unique_opcodes(&strategy_instructions);
    assert_eq!(catalog.len(), VM_OPCODE_COUNT);
    for fixture in fixtures() {
        assert_eq!(unique_opcodes(&fixture), catalog);
    }
}

#[test]
fn field_walk_draws_are_pinned_for_every_opcode() {
    let expected: Vec<String> = FIELD_WALK_PINS.iter().map(|&pin| pin.to_owned()).collect();
    assert_eq!(field_walk_pins(), expected);
}

#[test]
fn slot_operator_draws_are_pinned() {
    let program = slot_program();
    let small: [SlotOperator; 2] = [apply_mutate_slot_address, apply_mutate_paired_slot_address];
    let std: [StdSlotOperator; 2] = [apply_mutate_slot_address, apply_mutate_paired_slot_address];
    let records = (
        paired_slot_groups(&program),
        small.map(|operator| slot_records(&program, operator)),
        std.map(|operator| slot_records(&program, operator)),
        slot_records::<SmallRng>(&[VmInstruction::Halt], apply_mutate_slot_address),
        slot_records::<SmallRng>(&[VmInstruction::Halt], apply_mutate_paired_slot_address),
    );
    assert_eq!(&json_sha256(&records)[..16], SLOT_OPERATOR_PIN);
}

const SLOT_OPERATOR_PIN: &str = "31899c26a0939744";

const FIELD_WALK_PINS: [&str; 40] = [
    "Noop a45717eb23679ffb",
    "LoadConst 82f547c3b23cfc34",
    "Move 5db7ff9022246ab7",
    "Add 5280a89742afcbfb",
    "Sub d1639d024bc0c13e",
    "Mul ab814d2fc072d4e3",
    "Div 090e27e092bb5d68",
    "Min 29286a7e7f65602b",
    "Max 72007449c3090be4",
    "Abs e46e8bfb4523e2a2",
    "Neg 9c53a43fca3597d4",
    "Clamp01 028bffd72b4a8e8b",
    "CmpGt 599e429ddce58607",
    "CmpLt 0c6d8b7b38b181e3",
    "CmpEq 69d2de7f0b5118ad",
    "And 71a68fc9e8214ab9",
    "Or eae10859f06590c9",
    "Not 94f0b73d3a441dab",
    "ToI32 373a9884895d57cf",
    "ToU8 322378cc96af80e5",
    "ToBool f063490dea6e6465",
    "JumpIfZero a741fe2a12519517",
    "Jump 53e3aae838fbf4c6",
    "ReadInput 5e1334fa2ba2e81d",
    "WriteInternalPayload 849e3bd017ffa1f2",
    "WriteActionParam 8573aa6192cfc9f1",
    "AddVote 1a120470788ddb9f",
    "WriteSignal 0dd753b18206e58b",
    "WriteRouteGate f0d72ad841182e17",
    "ReadActionQueueLength c9424da914ea9a40",
    "ReadActionQueueType e377046495099be2",
    "ReadActionQueueParam 411e33ea81a8acb6",
    "SetPriorityBid 1ee4d567333e469b",
    "Halt 32cd11f095849f17",
    "LoadSlot 19f0362680aff82d",
    "StoreSlot 73764485ca1c2b98",
    "LoadSlotImm 81ebfed30da51f4a",
    "StoreSlotImm d790d741917d334d",
    "LoadSlotPrev b886ed4a6413128a",
    "ClearSlot ddde643987bc0098",
];
