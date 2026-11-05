//! The VM instruction set's one declaration (T30.F21, G31): each
//! [`VmInstruction`] opcode's operands, with their roles in field order, and
//! its effect class. Two exhaustive matches hold it: [`VmInstruction::operands_mut`]
//! and [`VmInstruction::effect`]. Every analysis, edit, mutation walk and
//! reader that classifies an instruction reads them, so a new opcode does not
//! compile until it is declared here.

use super::VmInstruction;

/// The most operands any opcode carries (`CmpEq`).
pub const MAX_OPERANDS: usize = 4;

/// What a write effect targets: the class a mesh annotation reports for an
/// instruction or graph sink that writes.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum MeshWriteClass {
    Route,
    Action,
    Memory,
    Payload,
    /// Held signal channels (T27.F02).
    Signal,
}

impl MeshWriteClass {
    /// Every write class, in declaration order.
    pub const ALL: [Self; 5] = [
        Self::Route,
        Self::Action,
        Self::Memory,
        Self::Payload,
        Self::Signal,
    ];
}

/// What an operand addresses. A role fixes the operand's width
/// ([`OperandRole::width`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OperandRole {
    /// The register the instruction writes.
    RegisterWrite,
    /// A register the instruction reads.
    RegisterRead,
    /// A register read whose value addresses shared memory.
    SlotRegister,
    /// A constant-pool index.
    Constant,
    /// An `input_refs` index.
    InputReference,
    /// The sub-index within the addressed input reference.
    InputSubIndex,
    /// A signed jump offset.
    JumpOffset,
    /// An immediate shared-memory slot.
    MemorySlot,
    /// An internal payload (output bus) slot.
    PayloadSlot,
    /// An action-parameter surface field.
    ActionParamField,
    /// A vote-sink catalog index.
    VoteSink,
    /// A held signal channel.
    SignalChannel,
    /// A route-gate slot.
    RouteGateSlot,
    /// A queued action's parameter slot.
    QueueParamSlot,
}

/// An operand's integer width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperandWidth {
    U8,
    U16,
    I32,
}

impl OperandRole {
    /// The width every operand of this role has.
    #[must_use]
    pub const fn width(self) -> OperandWidth {
        match self {
            Self::InputReference | Self::InputSubIndex => OperandWidth::U16,
            Self::JumpOffset => OperandWidth::I32,
            Self::RegisterWrite
            | Self::RegisterRead
            | Self::SlotRegister
            | Self::Constant
            | Self::MemorySlot
            | Self::PayloadSlot
            | Self::ActionParamField
            | Self::VoteSink
            | Self::SignalChannel
            | Self::RouteGateSlot
            | Self::QueueParamSlot => OperandWidth::U8,
        }
    }

    /// The operand reads a register: a [`Self::RegisterRead`] or a
    /// [`Self::SlotRegister`].
    #[must_use]
    pub const fn reads_register(self) -> bool {
        matches!(self, Self::RegisterRead | Self::SlotRegister)
    }

    /// The operand names a register, read or written.
    #[must_use]
    pub const fn is_register(self) -> bool {
        matches!(self, Self::RegisterWrite) || self.reads_register()
    }
}

/// An operand's value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperandValue {
    U8(u8),
    U16(u16),
    I32(i32),
}

impl OperandValue {
    #[must_use]
    pub const fn width(self) -> OperandWidth {
        match self {
            Self::U8(_) => OperandWidth::U8,
            Self::U16(_) => OperandWidth::U16,
            Self::I32(_) => OperandWidth::I32,
        }
    }

    #[must_use]
    pub const fn as_u8(self) -> Option<u8> {
        match self {
            Self::U8(value) => Some(value),
            Self::U16(_) | Self::I32(_) => None,
        }
    }

    #[must_use]
    pub const fn as_u16(self) -> Option<u16> {
        match self {
            Self::U16(value) => Some(value),
            Self::U8(_) | Self::I32(_) => None,
        }
    }

    #[must_use]
    pub const fn as_i32(self) -> Option<i32> {
        match self {
            Self::I32(value) => Some(value),
            Self::U8(_) | Self::U16(_) => None,
        }
    }
}

/// A mutable operand field.
#[derive(Debug)]
pub enum OperandField<'a> {
    U8(&'a mut u8),
    U16(&'a mut u16),
    I32(&'a mut i32),
}

impl<'a> OperandField<'a> {
    /// The field's current value.
    #[must_use]
    pub fn value(&self) -> OperandValue {
        match self {
            Self::U8(field) => OperandValue::U8(**field),
            Self::U16(field) => OperandValue::U16(**field),
            Self::I32(field) => OperandValue::I32(**field),
        }
    }

    #[must_use]
    pub fn into_u8(self) -> Option<&'a mut u8> {
        match self {
            Self::U8(field) => Some(field),
            Self::U16(_) | Self::I32(_) => None,
        }
    }

    #[must_use]
    pub fn into_u16(self) -> Option<&'a mut u16> {
        match self {
            Self::U16(field) => Some(field),
            Self::U8(_) | Self::I32(_) => None,
        }
    }

    #[must_use]
    pub fn into_i32(self) -> Option<&'a mut i32> {
        match self {
            Self::I32(field) => Some(field),
            Self::U8(_) | Self::U16(_) => None,
        }
    }
}

/// An instruction's operands with their roles, in field order; at most
/// [`MAX_OPERANDS`], held inline.
#[derive(Debug)]
pub struct Operands<T> {
    slots: [Option<(OperandRole, T)>; MAX_OPERANDS],
}

impl<T> Operands<T> {
    fn new<const N: usize>(operands: [(OperandRole, T); N]) -> Self {
        const { assert!(N <= MAX_OPERANDS) };
        let mut slots = [None, None, None, None];
        for (slot, operand) in slots.iter_mut().zip(operands) {
            *slot = Some(operand);
        }
        Self { slots }
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.slots.iter().take_while(|slot| slot.is_some()).count()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.slots[0].is_none()
    }

    /// The operands, in field order.
    pub fn iter(&self) -> impl Iterator<Item = &(OperandRole, T)> {
        self.slots.iter().flatten()
    }

    /// The first operand of `role`.
    #[must_use]
    pub fn of_role(self, role: OperandRole) -> Option<T> {
        self.into_iter()
            .find_map(|(declared, operand)| (declared == role).then_some(operand))
    }

    fn map<U>(self, mut f: impl FnMut(T) -> U) -> Operands<U> {
        Operands {
            slots: self
                .slots
                .map(|slot| slot.map(|(role, operand)| (role, f(operand)))),
        }
    }
}

impl<T> IntoIterator for Operands<T> {
    type Item = (OperandRole, T);
    type IntoIter =
        std::iter::Flatten<std::array::IntoIter<Option<(OperandRole, T)>, MAX_OPERANDS>>;

    fn into_iter(self) -> Self::IntoIter {
        self.slots.into_iter().flatten()
    }
}

/// Which shared-memory copy a read addresses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MemoryEpoch {
    /// This tick's working memory.
    Current,
    /// The previous tick's snapshot.
    Previous,
}

impl MemoryEpoch {
    #[must_use]
    pub const fn is_previous(self) -> bool {
        matches!(self, Self::Previous)
    }
}

/// What executing an instruction does beyond its register operands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VmEffect {
    /// Register arithmetic, moves and comparisons only.
    None,
    /// Moves the program counter.
    Branch,
    /// Ends the dispatch.
    Terminal,
    /// Reads an input reference.
    InputRead,
    /// Reads the action queue.
    ActionQueueRead,
    /// Reads shared memory.
    SharedMemoryRead(MemoryEpoch),
    /// Writes an output surface, split as the mesh annotations split it.
    Write(MeshWriteClass),
}

impl VmEffect {
    /// An output (side-effecting write) instruction's effect.
    #[must_use]
    pub const fn is_write(self) -> bool {
        matches!(self, Self::Write(_))
    }

    /// A shared-memory read or a memory write.
    #[must_use]
    pub const fn is_shared_memory_access(self) -> bool {
        matches!(
            self,
            Self::SharedMemoryRead(_) | Self::Write(MeshWriteClass::Memory)
        )
    }
}

fn op<T>(role: OperandRole, field: T) -> (OperandRole, T) {
    (role, field)
}

impl VmInstruction {
    /// The instruction's operand fields with their roles, in the enum's
    /// field order: the declaration's operand half.
    #[must_use]
    pub fn operands_mut(&mut self) -> Operands<OperandField<'_>> {
        use OperandField::{I32, U16, U8};
        use OperandRole::{
            ActionParamField, Constant, InputReference, InputSubIndex, JumpOffset, MemorySlot,
            PayloadSlot, QueueParamSlot, RegisterRead, RegisterWrite, RouteGateSlot, SignalChannel,
            SlotRegister, VoteSink,
        };
        match self {
            Self::Noop | Self::Halt => Operands::new([]),
            Self::LoadConst { dst, const_idx } => {
                Operands::new([op(RegisterWrite, U8(dst)), op(Constant, U8(const_idx))])
            }
            Self::Move { dst, src }
            | Self::Abs { dst, src }
            | Self::Neg { dst, src }
            | Self::Clamp01 { dst, src }
            | Self::Not { dst, src }
            | Self::ToI32 { dst, src }
            | Self::ToU8 { dst, src }
            | Self::ToBool { dst, src } => {
                Operands::new([op(RegisterWrite, U8(dst)), op(RegisterRead, U8(src))])
            }
            Self::Add { dst, a, b }
            | Self::Sub { dst, a, b }
            | Self::Mul { dst, a, b }
            | Self::Div { dst, a, b }
            | Self::Min { dst, a, b }
            | Self::Max { dst, a, b }
            | Self::CmpGt { dst, a, b }
            | Self::CmpLt { dst, a, b }
            | Self::And { dst, a, b }
            | Self::Or { dst, a, b } => Operands::new([
                op(RegisterWrite, U8(dst)),
                op(RegisterRead, U8(a)),
                op(RegisterRead, U8(b)),
            ]),
            Self::CmpEq { dst, a, b, eps } => Operands::new([
                op(RegisterWrite, U8(dst)),
                op(RegisterRead, U8(a)),
                op(RegisterRead, U8(b)),
                op(RegisterRead, U8(eps)),
            ]),
            Self::JumpIfZero { cond, offset } => {
                Operands::new([op(RegisterRead, U8(cond)), op(JumpOffset, I32(offset))])
            }
            Self::Jump { offset } => Operands::new([op(JumpOffset, I32(offset))]),
            Self::ReadInput {
                dst,
                ref_idx,
                sub_idx,
            } => Operands::new([
                op(RegisterWrite, U8(dst)),
                op(InputReference, U16(ref_idx)),
                op(InputSubIndex, U16(sub_idx)),
            ]),
            Self::WriteInternalPayload { slot_idx, src } => {
                Operands::new([op(PayloadSlot, U8(slot_idx)), op(RegisterRead, U8(src))])
            }
            Self::WriteActionParam { field_idx, src } => Operands::new([
                op(ActionParamField, U8(field_idx)),
                op(RegisterRead, U8(src)),
            ]),
            Self::AddVote { sink, src } => {
                Operands::new([op(VoteSink, U8(sink)), op(RegisterRead, U8(src))])
            }
            Self::WriteSignal { channel, src } => {
                Operands::new([op(SignalChannel, U8(channel)), op(RegisterRead, U8(src))])
            }
            Self::WriteRouteGate { slot, src } => {
                Operands::new([op(RouteGateSlot, U8(slot)), op(RegisterRead, U8(src))])
            }
            Self::ReadActionQueueLength { dst } => Operands::new([op(RegisterWrite, U8(dst))]),
            Self::ReadActionQueueType { index_src, dst } => {
                Operands::new([op(RegisterRead, U8(index_src)), op(RegisterWrite, U8(dst))])
            }
            Self::ReadActionQueueParam {
                index_src,
                param_slot,
                dst,
            } => Operands::new([
                op(RegisterRead, U8(index_src)),
                op(QueueParamSlot, U8(param_slot)),
                op(RegisterWrite, U8(dst)),
            ]),
            Self::SetPriorityBid { src } => Operands::new([op(RegisterRead, U8(src))]),
            Self::LoadSlot { dst, slot_reg } => {
                Operands::new([op(RegisterWrite, U8(dst)), op(SlotRegister, U8(slot_reg))])
            }
            Self::StoreSlot { slot_reg, src } => {
                Operands::new([op(SlotRegister, U8(slot_reg)), op(RegisterRead, U8(src))])
            }
            Self::LoadSlotImm { dst, slot_idx } | Self::LoadSlotPrev { dst, slot_idx } => {
                Operands::new([op(RegisterWrite, U8(dst)), op(MemorySlot, U8(slot_idx))])
            }
            Self::StoreSlotImm { slot_idx, src } => {
                Operands::new([op(MemorySlot, U8(slot_idx)), op(RegisterRead, U8(src))])
            }
            Self::ClearSlot { slot_idx } => Operands::new([op(MemorySlot, U8(slot_idx))]),
        }
    }

    /// The instruction's effect class: the declaration's effect half.
    #[must_use]
    pub const fn effect(&self) -> VmEffect {
        match self {
            Self::Noop
            | Self::LoadConst { .. }
            | Self::Move { .. }
            | Self::Add { .. }
            | Self::Sub { .. }
            | Self::Mul { .. }
            | Self::Div { .. }
            | Self::Min { .. }
            | Self::Max { .. }
            | Self::Abs { .. }
            | Self::Neg { .. }
            | Self::Clamp01 { .. }
            | Self::CmpGt { .. }
            | Self::CmpLt { .. }
            | Self::CmpEq { .. }
            | Self::And { .. }
            | Self::Or { .. }
            | Self::Not { .. }
            | Self::ToI32 { .. }
            | Self::ToU8 { .. }
            | Self::ToBool { .. } => VmEffect::None,
            Self::JumpIfZero { .. } | Self::Jump { .. } => VmEffect::Branch,
            Self::Halt => VmEffect::Terminal,
            Self::ReadInput { .. } => VmEffect::InputRead,
            Self::ReadActionQueueLength { .. }
            | Self::ReadActionQueueType { .. }
            | Self::ReadActionQueueParam { .. } => VmEffect::ActionQueueRead,
            Self::LoadSlot { .. } | Self::LoadSlotImm { .. } => {
                VmEffect::SharedMemoryRead(MemoryEpoch::Current)
            }
            Self::LoadSlotPrev { .. } => VmEffect::SharedMemoryRead(MemoryEpoch::Previous),
            Self::WriteInternalPayload { .. } => VmEffect::Write(MeshWriteClass::Payload),
            Self::WriteActionParam { .. } | Self::AddVote { .. } | Self::SetPriorityBid { .. } => {
                VmEffect::Write(MeshWriteClass::Action)
            }
            Self::WriteSignal { .. } => VmEffect::Write(MeshWriteClass::Signal),
            Self::WriteRouteGate { .. } => VmEffect::Write(MeshWriteClass::Route),
            Self::StoreSlot { .. } | Self::StoreSlotImm { .. } | Self::ClearSlot { .. } => {
                VmEffect::Write(MeshWriteClass::Memory)
            }
        }
    }

    /// The operands' values with their roles, in field order: the read-only
    /// view of [`Self::operands_mut`].
    #[must_use]
    pub fn operands(&self) -> Operands<OperandValue> {
        let mut copy = *self;
        copy.operands_mut().map(|field| field.value())
    }

    /// The value of the instruction's first operand of `role`.
    #[must_use]
    pub fn operand(&self, role: OperandRole) -> Option<OperandValue> {
        self.operands().of_role(role)
    }

    /// The instruction's first operand field of `role`.
    #[must_use]
    pub fn operand_mut(&mut self, role: OperandRole) -> Option<OperandField<'_>> {
        self.operands_mut().of_role(role)
    }
}

#[cfg(test)]
pub(crate) mod strategies {
    //! Proptest strategies over every opcode, shared by the genome's serde
    //! round-trip and the declaration's agreement with the interpreter.

    use proptest::prelude::*;
    use proptest::strategy::Union;

    use crate::genome::VmInstruction;

    fn nullary(instr: VmInstruction) -> BoxedStrategy<VmInstruction> {
        Just(instr).boxed()
    }

    fn unary(make: fn(u8) -> VmInstruction) -> BoxedStrategy<VmInstruction> {
        any::<u8>().prop_map(make).boxed()
    }

    fn binary(make: fn(u8, u8) -> VmInstruction) -> BoxedStrategy<VmInstruction> {
        (any::<u8>(), any::<u8>())
            .prop_map(move |(x, y)| make(x, y))
            .boxed()
    }

    fn ternary(make: fn(u8, u8, u8) -> VmInstruction) -> BoxedStrategy<VmInstruction> {
        (any::<u8>(), any::<u8>(), any::<u8>())
            .prop_map(move |(x, y, z)| make(x, y, z))
            .boxed()
    }

    /// One strategy per opcode, each with arbitrary operands.
    pub(crate) fn vm_opcode_strategies() -> Vec<BoxedStrategy<VmInstruction>> {
        use VmInstruction::*;
        vec![
            nullary(Noop),
            binary(|dst, const_idx| LoadConst { dst, const_idx }),
            binary(|dst, src| Move { dst, src }),
            ternary(|dst, a, b| Add { dst, a, b }),
            ternary(|dst, a, b| Sub { dst, a, b }),
            ternary(|dst, a, b| Mul { dst, a, b }),
            ternary(|dst, a, b| Div { dst, a, b }),
            ternary(|dst, a, b| Min { dst, a, b }),
            ternary(|dst, a, b| Max { dst, a, b }),
            binary(|dst, src| Abs { dst, src }),
            binary(|dst, src| Neg { dst, src }),
            binary(|dst, src| Clamp01 { dst, src }),
            ternary(|dst, a, b| CmpGt { dst, a, b }),
            ternary(|dst, a, b| CmpLt { dst, a, b }),
            (any::<u8>(), any::<u8>(), any::<u8>(), any::<u8>())
                .prop_map(|(dst, a, b, eps)| CmpEq { dst, a, b, eps })
                .boxed(),
            ternary(|dst, a, b| And { dst, a, b }),
            ternary(|dst, a, b| Or { dst, a, b }),
            binary(|dst, src| Not { dst, src }),
            binary(|dst, src| ToI32 { dst, src }),
            binary(|dst, src| ToU8 { dst, src }),
            binary(|dst, src| ToBool { dst, src }),
            (any::<u8>(), any::<i32>())
                .prop_map(|(cond, offset)| JumpIfZero { cond, offset })
                .boxed(),
            any::<i32>().prop_map(|offset| Jump { offset }).boxed(),
            (any::<u8>(), any::<u16>(), any::<u16>())
                .prop_map(|(dst, ref_idx, sub_idx)| ReadInput {
                    dst,
                    ref_idx,
                    sub_idx,
                })
                .boxed(),
            binary(|slot_idx, src| WriteInternalPayload { slot_idx, src }),
            binary(|field_idx, src| WriteActionParam { field_idx, src }),
            binary(|sink, src| AddVote { sink, src }),
            binary(|channel, src| WriteSignal { channel, src }),
            binary(|slot, src| WriteRouteGate { slot, src }),
            unary(|dst| ReadActionQueueLength { dst }),
            binary(|index_src, dst| ReadActionQueueType { index_src, dst }),
            ternary(|index_src, param_slot, dst| ReadActionQueueParam {
                index_src,
                param_slot,
                dst,
            }),
            unary(|src| SetPriorityBid { src }),
            nullary(Halt),
            binary(|dst, slot_reg| LoadSlot { dst, slot_reg }),
            binary(|slot_reg, src| StoreSlot { slot_reg, src }),
            binary(|dst, slot_idx| LoadSlotImm { dst, slot_idx }),
            binary(|slot_idx, src| StoreSlotImm { slot_idx, src }),
            binary(|dst, slot_idx| LoadSlotPrev { dst, slot_idx }),
            unary(|slot_idx| ClearSlot { slot_idx }),
        ]
    }

    /// Every opcode with arbitrary operands.
    pub(crate) fn any_vm_instruction() -> impl Strategy<Value = VmInstruction> {
        Union::new(vm_opcode_strategies())
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::strategies::any_vm_instruction;

    proptest! {
        /// Every declared operand has its role's width.
        #[test]
        fn declared_operands_have_their_roles_width(instr in any_vm_instruction()) {
            for (role, value) in instr.operands() {
                prop_assert_eq!(value.width(), role.width());
            }
        }
    }
}
