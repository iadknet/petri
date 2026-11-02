//! The `PickUp` and `Place` actions (T28.F01): caching and seed dispersal.
//! A creature picks one bite of food off a neighbour cell into a carry slot
//! and sets it down on another; each act is one transaction booking its
//! handling effort in the energy ledger and the food it moved in the
//! material ledger.

use super::ActionInputs;
use crate::config::OrdinaryFoodTypeId;
use crate::contracts::{ActionOutcome, ActionResult, ActionType, CreatureId, Direction, Position};
use crate::creature::carry::Carried;
use crate::kernel::WorldState;
use crate::ledger::{DeathCause, MaterialFlow};

/// The neighbour cell of `actor` in `dir` a carry act can reach: on the
/// world and not a barrier. Occupancy is not read: a cell under a creature
/// can be picked from and placed on.
fn carry_target(inputs: &ActionInputs<'_>, actor: CreatureId, dir: Direction) -> Option<Position> {
    inputs
        .world
        .resolve_neighbor(inputs.creatures[actor].position, dir)
        .filter(|&target| !inputs.world.is_barrier(target))
}

/// Debit the handling effort of a carry act of `kind` (base
/// `energy.costs.handling_cost`, floored at `NoOp`'s) and book it to the
/// kind's charge.
fn pay_handling(
    inputs: &mut ActionInputs<'_>,
    id: CreatureId,
    kind: ActionType,
    cause: DeathCause,
) -> f64 {
    let effort = super::pay_effort(
        &mut inputs.creatures[id],
        &inputs.config.energy,
        inputs.config.energy.costs.handling_cost,
        cause,
    );
    inputs.flows.action_charges[kind] += effort;
    effort
}

/// The densest food type on `cell`: the highest density, ties to the lowest
/// index; `None` when no type is above zero.
fn densest_type(world: &WorldState, cell: Position) -> Option<OrdinaryFoodTypeId> {
    let mut densest = None;
    let mut best = 0.0;
    for index in 0..world.food().food_type_count() {
        let Ok(raw) = u16::try_from(index) else {
            break;
        };
        let type_idx = OrdinaryFoodTypeId::new(raw);
        let density = world.food_at_type(cell, type_idx);
        if density > best {
            best = density;
            densest = Some(type_idx);
        }
    }
    densest
}

/// Apply a PickUp action: take the whole bite of the densest food type on
/// the neighbour cell in `dir` into carry slot `slot`.
///
/// The handling effort is paid first, whatever the outcome. Then, in order:
/// an occupied slot is `SlotOccupied`; an off-world or barrier target is
/// `Blocked`; a cell with no food above zero is `NoFood`; else the bite is
/// eaten off the cell (grazing bites as for an eat), stored in the slot and
/// booked as picked up, `Success` with the amount and its type.
pub(crate) fn apply_pick_up(
    inputs: &mut ActionInputs<'_>,
    id: CreatureId,
    dir: Direction,
    slot: u8,
) -> (ActionResult, Option<OrdinaryFoodTypeId>) {
    let effort = pay_handling(inputs, id, ActionType::PickUp, DeathCause::ActionPickUp);
    let rejected = |outcome| (ActionResult::new(outcome, effort), None);
    let slot = usize::from(slot);
    if inputs.creatures[id].carried.get(slot).is_some() {
        return rejected(ActionOutcome::SlotOccupied);
    }
    let Some(target) = carry_target(inputs, id, dir) else {
        return rejected(ActionOutcome::Blocked);
    };
    let Some(type_idx) = densest_type(inputs.world, target) else {
        return rejected(ActionOutcome::NoFood);
    };
    let amount = inputs.world.consume_food_type(target, type_idx, 0.0);
    let stored = inputs.creatures[id]
        .carried
        .store(slot, Carried::Food { type_idx, amount });
    debug_assert!(stored.is_ok(), "the slot was checked empty");
    inputs
        .material
        .book(MaterialFlow::FoodPickedUp, type_idx, amount);
    (
        ActionResult::new(ActionOutcome::Success, effort).with_amount(amount),
        Some(type_idx),
    )
}

/// Apply a Place action: set carry slot `slot`'s food down on the neighbour
/// cell in `dir`.
///
/// The handling effort is paid first, whatever the outcome. Then, in order:
/// an empty slot is `SlotEmpty`; an off-world or barrier target is
/// `Blocked`; a cell already at `max_density` of the food's type is
/// `NoRoom`; else the food is added up to the bound. An addition `f32`
/// rounding absorbs is `NoRoom` with the slot unchanged; otherwise the slot
/// keeps the remainder when positive and empties otherwise, and the moved
/// amount is booked as placed, `Success` with it and its type. Placement
/// changes neither grazing nor fertility.
pub(crate) fn apply_place(
    inputs: &mut ActionInputs<'_>,
    id: CreatureId,
    dir: Direction,
    slot: u8,
) -> (ActionResult, Option<OrdinaryFoodTypeId>) {
    let effort = pay_handling(inputs, id, ActionType::Place, DeathCause::ActionPlace);
    let rejected = |outcome| (ActionResult::new(outcome, effort), None);
    let slot = usize::from(slot);
    let Some(Carried::Food { type_idx, amount }) = inputs.creatures[id].carried.get(slot) else {
        return rejected(ActionOutcome::SlotEmpty);
    };
    let Some(target) = carry_target(inputs, id, dir) else {
        return rejected(ActionOutcome::Blocked);
    };
    let room = inputs.config.world.food.max_density - inputs.world.food_at_type(target, type_idx);
    if room <= 0.0 {
        return rejected(ActionOutcome::NoRoom);
    }
    let moved = inputs.world.add_food(target, type_idx, amount);
    if moved <= 0.0 {
        return rejected(ActionOutcome::NoRoom);
    }
    let carried = &mut inputs.creatures[id].carried;
    carried.take(slot);
    let remainder = amount - moved;
    if remainder > 0.0 {
        let kept = carried.store(
            slot,
            Carried::Food {
                type_idx,
                amount: remainder,
            },
        );
        debug_assert!(kept.is_ok(), "the slot was just emptied");
    }
    inputs
        .material
        .book(MaterialFlow::FoodPlaced, type_idx, moved);
    (
        ActionResult::new(ActionOutcome::Success, effort).with_amount(moved),
        Some(type_idx),
    )
}
