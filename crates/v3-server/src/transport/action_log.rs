//! The server-owned action-log entry (T30.F01 invariant 8): the fields and
//! variant names of the core entry, whose outcome and amount the commit step
//! derives from the applied action result (T30.F06).

use serde::Serialize;
use v3_core::contracts::{
    ActionOutcome as CoreOutcome, ActionType as CoreActionType, OrdinaryFoodTypeId,
};
use v3_core::creature::action_log::ActionLogEntry as CoreEntry;

/// An action's kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum ActionType {
    NoOp,
    Eat,
    Move,
    Reproduce,
    StealEnergy,
    GiveEnergy,
    PickUp,
    Place,
}

impl From<CoreActionType> for ActionType {
    fn from(action: CoreActionType) -> Self {
        match action {
            CoreActionType::NoOp => Self::NoOp,
            CoreActionType::Eat => Self::Eat,
            CoreActionType::Move => Self::Move,
            CoreActionType::Reproduce => Self::Reproduce,
            CoreActionType::StealEnergy => Self::StealEnergy,
            CoreActionType::GiveEnergy => Self::GiveEnergy,
            CoreActionType::PickUp => Self::PickUp,
            CoreActionType::Place => Self::Place,
        }
    }
}

/// How an action ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum ActionOutcome {
    Success,
    NoFood,
    Blocked,
    InvalidTarget,
    EnergyConstraints,
    PopulationCap,
    TransferredAndKilled,
    NoVictim,
    AgeConstraints,
    NoRecipient,
    NothingToTake,
    NothingToGive,
    LitterTooSmall,
    SlotOccupied,
    SlotEmpty,
    NoRoom,
}

impl From<CoreOutcome> for ActionOutcome {
    fn from(outcome: CoreOutcome) -> Self {
        match outcome {
            CoreOutcome::Success => Self::Success,
            CoreOutcome::NoFood => Self::NoFood,
            CoreOutcome::Blocked => Self::Blocked,
            CoreOutcome::InvalidTarget => Self::InvalidTarget,
            CoreOutcome::EnergyConstraints => Self::EnergyConstraints,
            CoreOutcome::PopulationCap => Self::PopulationCap,
            CoreOutcome::TransferredAndKilled => Self::TransferredAndKilled,
            CoreOutcome::NoVictim => Self::NoVictim,
            CoreOutcome::AgeConstraints => Self::AgeConstraints,
            CoreOutcome::NoRecipient => Self::NoRecipient,
            CoreOutcome::NothingToTake => Self::NothingToTake,
            CoreOutcome::NothingToGive => Self::NothingToGive,
            CoreOutcome::LitterTooSmall => Self::LitterTooSmall,
            CoreOutcome::SlotOccupied => Self::SlotOccupied,
            CoreOutcome::SlotEmpty => Self::SlotEmpty,
            CoreOutcome::NoRoom => Self::NoRoom,
        }
    }
}

/// One action-log record.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ActionLogEntry {
    pub tick: u64,
    pub action_type: ActionType,
    pub outcome: ActionOutcome,
    /// Direction index `0..8`, or `NO_DIRECTION` when the action has none.
    pub direction: u8,
    pub energy_before: f32,
    pub energy_after: f32,
    /// Food eaten, energy taken or given, or the transfer fraction of a
    /// reproduction, or the food a pick-up took or a place set down; 0 for a
    /// move or a no-op.
    pub amount: f32,
    /// The food type an Eat selected, or a successful pick-up or place
    /// moved; `null` otherwise.
    pub food_type: Option<OrdinaryFoodTypeId>,
    pub priority_bid: f32,
}

impl From<&CoreEntry> for ActionLogEntry {
    fn from(entry: &CoreEntry) -> Self {
        Self {
            tick: entry.tick,
            action_type: entry.action_type.into(),
            outcome: entry.outcome.into(),
            direction: entry.direction,
            energy_before: entry.energy_before,
            energy_after: entry.energy_after,
            amount: entry.amount,
            food_type: entry.food_type,
            priority_bid: entry.priority_bid,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every core variant has a wire variant of the same JSON name, and the
    /// wire enums have no other variant.
    #[test]
    fn action_type_and_outcome_are_pinned_to_the_core_enums() {
        for action in CoreActionType::ALL {
            assert_eq!(
                serde_json::to_value(action).unwrap(),
                serde_json::to_value(ActionType::from(action)).unwrap()
            );
        }
        assert_eq!(
            <ActionType as ts_rs::TS>::decl(&ts_rs::Config::new())
                .matches('"')
                .count()
                / 2,
            CoreActionType::ALL.len()
        );
        for outcome in CoreOutcome::ALL {
            assert_eq!(
                outcome.as_key(),
                serde_json::to_value(ActionOutcome::from(outcome)).unwrap()
            );
        }
        assert_eq!(
            <ActionOutcome as ts_rs::TS>::decl(&ts_rs::Config::new())
                .matches('"')
                .count()
                / 2,
            CoreOutcome::ALL.len()
        );
    }
}
