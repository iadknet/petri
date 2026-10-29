//! T30.F05: the VM program edits, moved from `mutation::vm` with their
//! splice and jump-repair tests.
use proptest::prelude::*;

use crate::genome::analysis::{vm_forward_slice, vm_jump_target};
use crate::genome::vm_edit::{
    insert_new_instruction_with_reference_repair, remap_register_refs,
    splice_program_with_reference_repair, RegisterResize, SpliceInstruction, VmEditError,
};
use crate::genome::{VmBackendDef, VmInstruction};

proptest! {
    #[test]
    fn insertion_preserves_old_jump_target_for_every_offset_and_boundary(
        offset in any::<i32>(),
        insert_at in 0usize..=4,
    ) {
        let mut program = vec![
            VmInstruction::Jump { offset },
            VmInstruction::AddVote { sink: 0, src: 0 },
            VmInstruction::AddVote { sink: 1, src: 0 },
            VmInstruction::Halt,
        ];
        let old_target = vm_jump_target(0, offset, program.len());

        insert_new_instruction_with_reference_repair(
            &mut program,
            insert_at,
            VmInstruction::Noop,
        )
        .unwrap();

        let new_pc = usize::from(insert_at == 0);
        let VmInstruction::Jump { offset } = program[new_pc] else {
            panic!("the old jump must survive insertion");
        };
        let expected_target = old_target + usize::from(old_target >= insert_at);
        prop_assert_eq!(
            vm_jump_target(new_pc, offset, program.len()),
            expected_target,
        );
    }

    #[test]
    fn deletion_preserves_or_redirects_old_jump_targets(
        offset in any::<i32>(),
        delete_at in 1usize..5,
    ) {
        let mut program = vec![
            VmInstruction::Jump { offset },
            VmInstruction::AddVote { sink: 0, src: 0 },
            VmInstruction::AddVote { sink: 1, src: 0 },
            VmInstruction::AddVote { sink: 9, src: 0 },
            VmInstruction::Halt,
        ];
        let old_target = vm_jump_target(0, offset, program.len());

        splice_program_with_reference_repair(&mut program, delete_at..delete_at + 1, vec![])
            .unwrap();

        let VmInstruction::Jump { offset } = program[0] else {
            panic!("the old jump must survive deletion");
        };
        let redirected_old_target = if old_target == delete_at {
            (old_target + 1) % 5
        } else {
            old_target
        };
        let expected_target = redirected_old_target
            - usize::from(redirected_old_target > delete_at);
        prop_assert_eq!(
            vm_jump_target(0, offset, program.len()),
            expected_target,
        );
    }

    #[test]
    fn copied_jumps_follow_copied_internal_targets_and_old_jumps_keep_originals(
        old_offset in any::<i32>(),
        insert_at in 0usize..=5,
    ) {
        let mut program = vec![
            VmInstruction::Jump { offset: old_offset },
            VmInstruction::Jump { offset: 0 },
            VmInstruction::AddVote { sink: 0, src: 0 },
            VmInstruction::AddVote { sink: 1, src: 0 },
            VmInstruction::Halt,
        ];
        let old_target = vm_jump_target(0, old_offset, program.len());
        let copied = [1, 2]
            .into_iter()
            .map(|source_index| SpliceInstruction {
                instruction: program[source_index].clone(),
                source_index: Some(source_index),
            })
            .collect();

        splice_program_with_reference_repair(&mut program, insert_at..insert_at, copied).unwrap();

        let old_jump_pc = 2 * usize::from(insert_at == 0);
        let VmInstruction::Jump { offset } = program[old_jump_pc] else {
            panic!("the old jump must survive copy insertion");
        };
        let expected_old_target = old_target + 2 * usize::from(old_target >= insert_at);
        prop_assert_eq!(
            vm_jump_target(old_jump_pc, offset, program.len()),
            expected_old_target,
        );
        let VmInstruction::Jump { offset } = program[insert_at] else {
            panic!("the copied jump must be at the copied source position");
        };
        prop_assert_eq!(
            vm_jump_target(insert_at, offset, program.len()),
            insert_at + 1,
        );
    }

    #[test]
    fn insertion_remaps_targets_when_the_old_jump_moves(
        offset in any::<i32>(),
        jump_pc in 0usize..6,
        insert_at in 0usize..=6,
    ) {
        let mut program = vec![VmInstruction::Noop; 6];
        program[jump_pc] = VmInstruction::Jump { offset };
        let old_target = vm_jump_target(jump_pc, offset, program.len());

        insert_new_instruction_with_reference_repair(
            &mut program,
            insert_at,
            VmInstruction::Noop,
        )
        .unwrap();

        let new_jump_pc = jump_pc + usize::from(jump_pc >= insert_at);
        let VmInstruction::Jump { offset } = program[new_jump_pc] else {
            panic!("the old jump must move with its instruction identity");
        };
        let expected_target = old_target + usize::from(old_target >= insert_at);
        prop_assert_eq!(
            vm_jump_target(new_jump_pc, offset, program.len()),
            expected_target,
        );
    }

    #[test]
    fn deletion_remaps_targets_when_the_old_jump_moves(
        offset in any::<i32>(),
        jump_pc in 0usize..6,
        delete_at in 0usize..6,
    ) {
        prop_assume!(jump_pc != delete_at);
        let mut program = vec![VmInstruction::Noop; 6];
        program[jump_pc] = VmInstruction::Jump { offset };
        let old_target = vm_jump_target(jump_pc, offset, program.len());

        splice_program_with_reference_repair(&mut program, delete_at..delete_at + 1, vec![])
            .unwrap();

        let new_jump_pc = jump_pc - usize::from(jump_pc > delete_at);
        let VmInstruction::Jump { offset } = program[new_jump_pc] else {
            panic!("the old jump must survive deletion");
        };
        let redirected = if old_target == delete_at {
            (old_target + 1) % 6
        } else {
            old_target
        };
        let expected_target = redirected - usize::from(redirected > delete_at);
        prop_assert_eq!(
            vm_jump_target(new_jump_pc, offset, program.len()),
            expected_target,
        );
    }

    #[test]
    fn replacement_keeps_incoming_targets_and_new_offsets_for_every_old_offset(
        offset in any::<i32>(),
        jump_pc in 0usize..5,
        replace_at in 0usize..5,
    ) {
        prop_assume!(jump_pc != replace_at);
        let mut program = vec![VmInstruction::Noop; 5];
        program[jump_pc] = VmInstruction::Jump { offset };
        let old_target = vm_jump_target(jump_pc, offset, program.len());

        splice_program_with_reference_repair(
            &mut program,
            replace_at..replace_at + 1,
            vec![SpliceInstruction {
                instruction: VmInstruction::Jump { offset: i32::MAX },
                source_index: None,
            }],
        )
        .unwrap();

        let VmInstruction::Jump { offset } = program[jump_pc] else {
            panic!("the surviving old jump must retain its opcode");
        };
        prop_assert_eq!(
            vm_jump_target(jump_pc, offset, program.len()),
            old_target,
        );
        let VmInstruction::Jump { offset } = program[replace_at] else {
            panic!("replacement jump must retain its authored opcode");
        };
        prop_assert_eq!(offset, i32::MAX);
    }
}

#[test]
fn splice_repair_handles_deleted_and_replaced_targets() {
    let mut middle_delete = vec![
        VmInstruction::Jump { offset: 0 },
        VmInstruction::AddVote { sink: 0, src: 0 },
        VmInstruction::AddVote { sink: 1, src: 0 },
    ];
    splice_program_with_reference_repair(&mut middle_delete, 1..2, vec![]).unwrap();
    let VmInstruction::Jump { offset } = middle_delete[0] else {
        panic!("jump must survive deletion");
    };
    assert_eq!(
        vm_jump_target(0, offset, middle_delete.len()),
        1,
        "a deleted middle target follows the first survivor"
    );
    assert!(matches!(
        middle_delete[1],
        VmInstruction::AddVote { sink: 1, src: 0 }
    ));

    let mut tail_delete = vec![
        VmInstruction::Jump { offset: 1 },
        VmInstruction::Noop,
        VmInstruction::AddVote { sink: 9, src: 0 },
    ];
    splice_program_with_reference_repair(&mut tail_delete, 2..3, vec![]).unwrap();
    let VmInstruction::Jump { offset } = tail_delete[0] else {
        panic!("jump must survive deletion");
    };
    assert_eq!(vm_jump_target(0, offset, tail_delete.len()), 0);
    assert_eq!(
        offset, -1,
        "the wrapped target must use canonical offset encoding"
    );

    let mut replacement = vec![VmInstruction::Jump { offset: 0 }, VmInstruction::Noop];
    splice_program_with_reference_repair(
        &mut replacement,
        1..2,
        vec![SpliceInstruction {
            instruction: VmInstruction::Jump { offset: i32::MAX },
            source_index: None,
        }],
    )
    .unwrap();
    let VmInstruction::Jump { offset } = replacement[0] else {
        panic!("incoming jump must survive replacement");
    };
    assert_eq!(vm_jump_target(0, offset, replacement.len()), 1);
    assert!(matches!(
        replacement[1],
        VmInstruction::Jump { offset: i32::MAX }
    ));
}

#[test]
fn copy_repair_uses_selected_copies_only_for_copied_jumps() {
    let mut program = vec![
        VmInstruction::Jump { offset: 1 },
        VmInstruction::Jump { offset: 0 },
        VmInstruction::AddVote { sink: 0, src: 0 },
        VmInstruction::Jump { offset: 0 },
        VmInstruction::AddVote { sink: 1, src: 0 },
        VmInstruction::Halt,
    ];
    let copies = [1, 2, 3]
        .into_iter()
        .map(|source_index| SpliceInstruction {
            instruction: program[source_index].clone(),
            source_index: Some(source_index),
        })
        .collect();

    splice_program_with_reference_repair(&mut program, 1..1, copies).unwrap();

    let jump_target = |pc| match program[pc] {
        VmInstruction::Jump { offset } => vm_jump_target(pc, offset, program.len()),
        _ => panic!("expected jump"),
    };
    assert_eq!(jump_target(0), 5, "old jump must keep the original target");
    assert_eq!(jump_target(1), 2, "copied internal target follows its copy");
    assert_eq!(
        jump_target(3),
        7,
        "copied external target follows the original"
    );
}

#[test]
fn noncontiguous_conditional_slice_copy_preserves_selected_target_identity() {
    let mut program = vec![
        VmInstruction::LoadConst {
            dst: 0,
            const_idx: 0,
        },
        VmInstruction::JumpIfZero { cond: 0, offset: 1 },
        VmInstruction::Noop,
        VmInstruction::WriteInternalPayload {
            slot_idx: 0,
            src: 0,
        },
        VmInstruction::Halt,
    ];
    let gene = vm_forward_slice(&program, 0).expect("LoadConst must seed a forward slice");
    assert_eq!(gene.indices, vec![0, 1, 3]);
    let copied = gene
        .indices
        .into_iter()
        .map(|source_index| SpliceInstruction {
            instruction: program[source_index].clone(),
            source_index: Some(source_index),
        })
        .collect();

    splice_program_with_reference_repair(&mut program, 2..2, copied).unwrap();

    let VmInstruction::JumpIfZero { offset, .. } = program[3] else {
        panic!("conditional source must be copied into the noncontiguous slice");
    };
    assert_eq!(vm_jump_target(3, offset, program.len()), 4);
    assert!(matches!(
        program[4],
        VmInstruction::WriteInternalPayload {
            slot_idx: 0,
            src: 0
        }
    ));
}

proptest! {
    #[test]
    fn splice_rejects_invalid_ranges_atomically(len in 1usize..16, start in 0usize..20, end in 0usize..20) {
        prop_assume!(start > end || end > len);
        let mut program = vec![VmInstruction::Noop; len];
        let before = program.clone();
        prop_assert_eq!(splice_program_with_reference_repair(&mut program, start..end, vec![]), Err(VmEditError::InvalidRange));
        prop_assert_eq!(program, before);
    }
}

fn vm_def(register_count: u8, program: Vec<VmInstruction>) -> VmBackendDef {
    VmBackendDef {
        register_count,
        constants: vec![],
        program,
    }
}

#[test]
fn register_count_moves_reads_width_and_the_removed_register() {
    let neutral = vec![VmInstruction::Move { dst: 0, src: 0 }];
    assert_eq!(
        vm_def(0, neutral.clone()).register_count_moves(),
        (false, false)
    );
    assert_eq!(
        vm_def(33, neutral.clone()).register_count_moves(),
        (false, false)
    );
    assert_eq!(
        vm_def(1, neutral.clone()).register_count_moves(),
        (true, false)
    );
    assert_eq!(
        vm_def(4, neutral.clone()).register_count_moves(),
        (true, true)
    );
    assert_eq!(vm_def(32, neutral).register_count_moves(), (false, true));
    // r7 canonicalizes to r3 under width 4, the register a shrink removes.
    let raw7 = vec![VmInstruction::Move { dst: 7, src: 7 }];
    assert_eq!(vm_def(4, raw7).register_count_moves(), (true, false));
}

#[test]
fn resize_canonicalizes_modulo_the_old_width_in_both_directions() {
    let mut grown = vm_def(4, vec![VmInstruction::Move { dst: 7, src: 6 }]);
    assert_eq!(grown.resize_registers(RegisterResize::Grow), Ok(()));
    assert_eq!(grown.register_count, 5);
    assert_eq!(grown.program, vec![VmInstruction::Move { dst: 3, src: 2 }]);

    let mut shrunk = vm_def(4, vec![VmInstruction::Move { dst: 6, src: 6 }]);
    assert_eq!(shrunk.resize_registers(RegisterResize::Shrink), Ok(()));
    assert_eq!(shrunk.register_count, 3);
    assert_eq!(shrunk.program, vec![VmInstruction::Move { dst: 2, src: 2 }]);
}

#[test]
fn a_move_the_def_does_not_admit_writes_nothing() {
    for (def, resize) in [
        (
            vm_def(4, vec![VmInstruction::Move { dst: 7, src: 7 }]),
            RegisterResize::Shrink,
        ),
        (vm_def(32, vec![VmInstruction::Halt]), RegisterResize::Grow),
        (vm_def(0, vec![VmInstruction::Halt]), RegisterResize::Grow),
    ] {
        let mut edited = def.clone();
        assert_eq!(
            edited.resize_registers(resize),
            Err(VmEditError::RegisterMove)
        );
        assert_eq!(edited, def);
    }
}

#[test]
fn dormant_tail_copy_guards_a_nonterminal_tail_with_halt() {
    let program = vec![
        VmInstruction::LoadConst {
            dst: 0,
            const_idx: 0,
        },
        VmInstruction::AddVote { sink: 0, src: 0 },
    ];
    let mut def = vm_def(1, program.clone());
    assert_eq!(def.copy_to_dormant_tail([0, 1]), Ok(()));
    let mut expected = program.clone();
    expected.push(VmInstruction::Halt);
    expected.extend(program);
    assert_eq!(def.program, expected);

    let mut def = vm_def(1, vec![VmInstruction::Noop, VmInstruction::Halt]);
    assert_eq!(def.copy_to_dormant_tail([0]), Ok(()));
    assert_eq!(
        def.program,
        vec![
            VmInstruction::Noop,
            VmInstruction::Halt,
            VmInstruction::Noop
        ]
    );
}

#[test]
fn dormant_tail_copy_rejects_a_source_past_the_end() {
    let mut def = vm_def(1, vec![VmInstruction::Noop]);
    let before = def.clone();
    assert_eq!(
        def.copy_to_dormant_tail([0, 1]),
        Err(VmEditError::SourceOutOfRange)
    );
    assert_eq!(def, before);
}

#[test]
fn remapped_block_copy_shifts_registers_and_splices_at_the_insert_point() {
    let mut def = vm_def(
        4,
        vec![
            VmInstruction::Add { dst: 0, a: 1, b: 3 },
            VmInstruction::Halt,
        ],
    );
    assert_eq!(def.copy_block_remapped(0..1, 2, 1), Ok(()));
    assert_eq!(
        def.program,
        vec![
            VmInstruction::Add { dst: 0, a: 1, b: 3 },
            VmInstruction::Add { dst: 2, a: 3, b: 1 },
            VmInstruction::Halt,
        ]
    );
}

#[test]
fn remapped_block_copy_rejects_a_source_past_the_end() {
    let mut def = vm_def(2, vec![VmInstruction::Noop]);
    let before = def.clone();
    assert_eq!(
        def.copy_block_remapped(0..2, 1, 0),
        Err(VmEditError::InvalidRange)
    );
    assert_eq!(def, before);
}

proptest! {
    /// A remap by `offset` is a cyclic shift of each canonical register:
    /// every remapped field equals `(raw % width + offset) % width`.
    #[test]
    fn remap_shifts_every_register_field_cyclically(
        raw in any::<u8>(),
        offset in any::<u8>(),
        width in 0u8..=32,
    ) {
        let rc = width.max(1);
        let mut instruction = VmInstruction::CmpEq { dst: raw, a: raw, b: raw, eps: raw };
        remap_register_refs(&mut instruction, offset, width);
        let expected =
            u8::try_from((u16::from(raw % rc) + u16::from(offset)) % u16::from(rc)).unwrap();
        prop_assert_eq!(
            instruction,
            VmInstruction::CmpEq { dst: expected, a: expected, b: expected, eps: expected }
        );
    }
}
