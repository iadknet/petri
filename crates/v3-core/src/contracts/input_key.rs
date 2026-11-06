//! The brain's input vocabulary (T30.F20): one row per input family, the
//! one declaration every key list in the workspace derives from.

use super::inputs::{
    DynamicIntrospectionKey, InputReference, StaticIntrospectionKey, WorldInputKey,
};
use super::OrdinaryFoodTypeId;

/// The input vocabulary: one row per input family, in catalog order (the
/// mutation sampler's table order), each `Variant => [shape reference]`.
/// A `fixed` row names its one reference, a `food` row its food-typed world
/// key, a `slot` row its slot-taking reference. The callback receives the
/// rows: `contracts` generates [`InputKey`](crate::contracts::InputKey) from
/// them, and a crate that keeps its own key type (the server's wire key)
/// generates that type's variants, so no second key list exists.
#[macro_export]
macro_rules! input_keys {
    ($callback:ident) => {
        $callback! {
            FoodHere => [food WorldInputKey::FoodHere],
            NeighborFoodRing => [food WorldInputKey::NeighborFoodRing],
            NeighborBarrierRing => [fixed World(WorldInputKey::NeighborBarrierRing)],
            NeighborOccupiedRing => [fixed World(WorldInputKey::NeighborOccupiedRing)],
            AgeTicks => [fixed StaticIntrospection(StaticIntrospectionKey::AgeTicks)],
            OwnRed => [fixed StaticIntrospection(StaticIntrospectionKey::OwnRed)],
            OwnGreen => [fixed StaticIntrospection(StaticIntrospectionKey::OwnGreen)],
            OwnBlue => [fixed StaticIntrospection(StaticIntrospectionKey::OwnBlue)],
            CarriedSlot0 => [fixed StaticIntrospection(StaticIntrospectionKey::CarriedSlot0)],
            CarriedSlot1 => [fixed StaticIntrospection(StaticIntrospectionKey::CarriedSlot1)],
            CarriedSlot2 => [fixed StaticIntrospection(StaticIntrospectionKey::CarriedSlot2)],
            CarriedSlot3 => [fixed StaticIntrospection(StaticIntrospectionKey::CarriedSlot3)],
            OwnSignals => [fixed OwnSignals],
            EnergyCurrent => [fixed DynamicIntrospection(DynamicIntrospectionKey::EnergyCurrent)],
            EnergyConsumedThisTick => [
                fixed DynamicIntrospection(DynamicIntrospectionKey::EnergyConsumedThisTick)
            ],
            ActionQueue => [fixed ActionQueue],
            AreaFoodSummary => [food WorldInputKey::AreaFoodSummary],
            AreaBarrierSummary => [fixed World(WorldInputKey::AreaBarrierSummary)],
            NearbyCreature => [fixed World(WorldInputKey::NearbyCreature)],
            AreaOccupancySummary => [fixed World(WorldInputKey::AreaOccupancySummary)],
            ActionVotes => [fixed ActionVotes],
            PreviousPassVotes => [fixed PreviousPassVotes],
            CommitCounts => [fixed CommitCounts],
            HopsThisTick => [fixed DynamicIntrospection(DynamicIntrospectionKey::HopsThisTick)],
            PreviousOutcome => [fixed PreviousOutcome],
            UpstreamSlot => [slot UpstreamSlot],
            UpstreamBus => [fixed UpstreamBus],
        }
    };
}

/// How a key's references vary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InputShape {
    /// One reference.
    Fixed,
    /// One reference per ordinary food type.
    FoodTyped,
    /// One reference per upstream output slot.
    UpstreamSlot,
}

/// A row's reference pattern, matching every reference of the key.
macro_rules! input_pattern {
    (fixed $($reference:tt)+) => { InputReference::$($reference)+ };
    (food $($key:tt)+) => { InputReference::World($($key)+ { .. }) };
    (slot $($reference:tt)+) => { InputReference::$($reference)+(_) };
}

/// A row's reference at `$type_idx` (a food row) or `$slot` (a slot row).
macro_rules! input_reference {
    ($type_idx:ident, $slot:ident, fixed $($reference:tt)+) => { InputReference::$($reference)+ };
    ($type_idx:ident, $slot:ident, food $($key:tt)+) => {
        InputReference::World($($key)+ { type_idx: $type_idx })
    };
    ($type_idx:ident, $slot:ident, slot $($reference:tt)+) => {
        InputReference::$($reference)+($slot)
    };
}

macro_rules! input_shape {
    (fixed $($reference:tt)+) => {
        InputShape::Fixed
    };
    (food $($key:tt)+) => {
        InputShape::FoodTyped
    };
    (slot $($reference:tt)+) => {
        InputShape::UpstreamSlot
    };
}

macro_rules! declare_input_keys {
    ($($variant:ident => [$($row:tt)+],)+) => {
        /// One brain input family (T30.F20): its `Ord` is the catalog order.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum InputKey {
            $($variant,)+
        }

        impl InputKey {
            /// Every key in catalog order, so `ALL[key as usize] == key`.
            pub const ALL: [Self; [$(Self::$variant),+].len()] = [$(Self::$variant),+];

            /// The variant name: the family's transport name.
            #[must_use]
            pub const fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => stringify!($variant),)+
                }
            }

            /// How the key's references vary.
            #[must_use]
            pub const fn shape(self) -> InputShape {
                match self {
                    $(Self::$variant => input_shape!($($row)+),)+
                }
            }

            /// The key's reference: a food-typed key's at `type_idx`, an
            /// upstream slot key's at `slot`; a fixed key ignores both.
            #[must_use]
            pub const fn reference(self, type_idx: OrdinaryFoodTypeId, slot: usize) -> InputReference {
                match self {
                    $(Self::$variant => input_reference!(type_idx, slot, $($row)+),)+
                }
            }

            /// The key of `reference`: exhaustive over every reference, so
            /// a new reference variant needs a vocabulary row to compile.
            #[must_use]
            pub const fn of(reference: &InputReference) -> Self {
                match reference {
                    $(input_pattern!($($row)+) => Self::$variant,)+
                }
            }
        }
    };
}

input_keys!(declare_input_keys);

impl InputKey {
    /// The key's world input key at `type_idx`; `None` for a non-world key.
    #[must_use]
    pub const fn world_key(self, type_idx: OrdinaryFoodTypeId) -> Option<WorldInputKey> {
        match self.reference(type_idx, 0) {
            InputReference::World(key) => Some(key),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contracts::OUTPUT_SLOT_COUNT;
    use proptest::prelude::*;

    #[test]
    fn the_catalog_is_twenty_seven_keys_in_declaration_order() {
        assert_eq!(InputKey::ALL.len(), 27);
        for (index, key) in InputKey::ALL.into_iter().enumerate() {
            assert_eq!(key as usize, index);
        }
        assert!(InputKey::ALL.windows(2).all(|pair| pair[0] < pair[1]));
        assert_eq!(InputKey::FoodHere.name(), "FoodHere");
        assert_eq!(InputKey::UpstreamBus.name(), "UpstreamBus");
        assert_eq!(InputKey::UpstreamSlot.shape(), InputShape::UpstreamSlot);
        assert_eq!(InputKey::AreaFoodSummary.shape(), InputShape::FoodTyped);
        assert_eq!(InputKey::HopsThisTick.shape(), InputShape::Fixed);
        // The four carry slot keys follow `OwnBlue` (T28.F01).
        assert_eq!(
            InputKey::CarriedSlot0 as usize,
            InputKey::OwnBlue as usize + 1
        );
        assert_eq!(InputKey::CarriedSlot3.name(), "CarriedSlot3");
        // `OwnSignals` follows `CarriedSlot3` (T27.F04).
        assert_eq!(
            InputKey::OwnSignals as usize,
            InputKey::CarriedSlot3 as usize + 1
        );
        assert_eq!(InputKey::OwnSignals.shape(), InputShape::Fixed);
    }

    /// `of` inverts the key's reference at food types 0 and 1 and slots 0
    /// and the last (T30.F20 invariant 2).
    #[test]
    fn of_inverts_every_keys_reference_at_the_edge_cases() {
        for key in InputKey::ALL {
            for type_idx in [0, 1].map(OrdinaryFoodTypeId::new) {
                for slot in [0, OUTPUT_SLOT_COUNT - 1] {
                    assert_eq!(InputKey::of(&key.reference(type_idx, slot)), key);
                }
            }
        }
    }

    proptest! {
        /// `of` inverts `reference` at every food type and slot, and only a
        /// key of the matching shape reads its parameter.
        #[test]
        fn of_inverts_reference(
            type_idx in any::<u16>(),
            slot in 0..OUTPUT_SLOT_COUNT,
        ) {
            let type_idx = OrdinaryFoodTypeId::new(type_idx);
            for key in InputKey::ALL {
                let reference = key.reference(type_idx, slot);
                prop_assert_eq!(InputKey::of(&reference), key);
                let food = reference.food_type_idx();
                prop_assert_eq!(food.is_some(), key.shape() == InputShape::FoodTyped);
                if food.is_some() {
                    prop_assert_eq!(food, Some(type_idx));
                }
                let read_slot = matches!(reference, InputReference::UpstreamSlot(s) if s == slot);
                prop_assert_eq!(read_slot, key.shape() == InputShape::UpstreamSlot);
            }
        }
    }
}
