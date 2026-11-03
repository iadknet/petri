//! The carry slots on a creature's body (T28.F01): caching and seed
//! dispersal. Each slot holds at most one carried item; the slots are
//! world-facing state, empty at every birth, never inherited and never in
//! the genome.

use crate::contracts::{OrdinaryFoodTypeId, CARRY_SLOT_COUNT};

/// One carried item.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Carried {
    /// One bite of food of `type_idx`, `amount` density units.
    Food {
        type_idx: OrdinaryFoodTypeId,
        amount: f32,
    },
    /// One barrier unit dug out of the ground (T28.F02).
    Barrier,
}

impl Carried {
    /// The slot's sensed code: 1 for food, 2 for a barrier (0 is an empty
    /// slot).
    #[must_use]
    pub const fn code(self) -> f32 {
        match self {
            Self::Food { .. } => 1.0,
            Self::Barrier => 2.0,
        }
    }
}

/// A creature's [`CARRY_SLOT_COUNT`] carry slots. A slot index at or past
/// the count names no slot: reads see it empty and stores fail.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CarriedSlots([Option<Carried>; CARRY_SLOT_COUNT]);

impl CarriedSlots {
    /// The item in slot `i`, if any.
    #[must_use]
    pub fn get(&self, i: usize) -> Option<Carried> {
        self.0.get(i).copied().flatten()
    }

    /// Store `item` in slot `i`; an occupied or absent slot hands the item
    /// back.
    pub fn store(&mut self, i: usize, item: Carried) -> Result<(), Carried> {
        match self.0.get_mut(i) {
            Some(slot @ None) => {
                *slot = Some(item);
                Ok(())
            }
            _ => Err(item),
        }
    }

    /// Empty slot `i` and return its item, if any.
    pub fn take(&mut self, i: usize) -> Option<Carried> {
        self.0.get_mut(i).and_then(Option::take)
    }

    /// The number of occupied slots.
    #[must_use]
    pub fn occupied(&self) -> u8 {
        self.0.iter().map(|slot| u8::from(slot.is_some())).sum()
    }

    /// Every carried item with its slot index, in slot order.
    pub fn iter(&self) -> impl Iterator<Item = (usize, Carried)> + '_ {
        self.0
            .iter()
            .enumerate()
            .filter_map(|(i, slot)| slot.map(|item| (i, item)))
    }

    /// Empty every slot and return the items, in slot order.
    pub fn drain(&mut self) -> impl Iterator<Item = Carried> + '_ {
        self.0.iter_mut().filter_map(Option::take)
    }

    /// Each slot's sensed code: 0 empty, 1 food, 2 a carried barrier
    /// (T28.F02).
    #[must_use]
    pub fn codes(&self) -> [f32; CARRY_SLOT_COUNT] {
        self.0.map(|slot| slot.map_or(0.0, Carried::code))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn food(type_raw: u16, amount: f32) -> Carried {
        Carried::Food {
            type_idx: OrdinaryFoodTypeId::new(type_raw),
            amount,
        }
    }

    #[test]
    fn an_empty_body_carries_nothing_and_reads_zero_codes() {
        let slots = CarriedSlots::default();
        assert_eq!(slots.occupied(), 0);
        assert_eq!(slots.codes(), [0.0; CARRY_SLOT_COUNT]);
        assert_eq!(slots.iter().count(), 0);
    }

    #[test]
    fn store_fails_on_an_occupied_slot_and_hands_the_item_back() {
        let mut slots = CarriedSlots::default();
        assert_eq!(slots.store(1, food(0, 0.5)), Ok(()));
        assert_eq!(slots.store(1, food(1, 0.25)), Err(food(1, 0.25)));
        assert_eq!(slots.get(1), Some(food(0, 0.5)));
        assert_eq!(slots.codes(), [0.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn a_slot_past_the_count_names_no_slot() {
        let mut slots = CarriedSlots::default();
        assert_eq!(
            slots.store(CARRY_SLOT_COUNT, food(0, 1.0)),
            Err(food(0, 1.0))
        );
        assert_eq!(slots.get(CARRY_SLOT_COUNT), None);
        assert_eq!(slots.take(CARRY_SLOT_COUNT), None);
    }

    #[test]
    fn a_carried_barrier_occupies_its_slot_and_reads_code_two() {
        let mut slots = CarriedSlots::default();
        slots.store(2, Carried::Barrier).unwrap();
        slots.store(0, food(0, 0.5)).unwrap();
        assert_eq!(slots.occupied(), 2);
        assert_eq!(slots.codes(), [1.0, 0.0, 2.0, 0.0]);
        assert_eq!(slots.store(2, food(0, 0.5)), Err(food(0, 0.5)));
        assert_eq!(slots.take(2), Some(Carried::Barrier));
    }

    #[test]
    fn drain_empties_every_slot_in_slot_order() {
        let mut slots = CarriedSlots::default();
        slots.store(3, food(2, 0.75)).unwrap();
        slots.store(0, food(0, 0.5)).unwrap();
        let drained: Vec<_> = slots.drain().collect();
        assert_eq!(drained, vec![food(0, 0.5), food(2, 0.75)]);
        assert_eq!(slots, CarriedSlots::default());
    }

    proptest! {
        /// Stores into free slots and takes back out: each take returns the
        /// item stored there, and `occupied`, `iter` and `codes` agree with
        /// the slots stored.
        #[test]
        fn store_then_take_returns_each_item_and_occupancy_follows(
            filled in proptest::array::uniform4(proptest::option::of(0.0_f32..4.0)),
        ) {
            let mut slots = CarriedSlots::default();
            for (i, amount) in filled.iter().enumerate() {
                if let Some(amount) = amount {
                    prop_assert_eq!(slots.store(i, food(0, *amount)), Ok(()));
                }
            }
            let expected = filled.iter().filter(|slot| slot.is_some()).count();
            prop_assert_eq!(usize::from(slots.occupied()), expected);
            prop_assert_eq!(slots.iter().count(), expected);
            for (i, amount) in filled.iter().enumerate() {
                prop_assert_eq!(slots.codes()[i], if amount.is_some() { 1.0 } else { 0.0 });
                prop_assert_eq!(slots.take(i), amount.map(|amount| food(0, amount)));
            }
            prop_assert_eq!(slots.occupied(), 0);
        }
    }
}
