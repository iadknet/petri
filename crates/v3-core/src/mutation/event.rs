//! Event-level result types shared by the mutation domains and the engine
//! (T30.F10): the leaf the domain modules import, so `types` can name their
//! operator enums without an import cycle.

use crate::contracts::votes::VoteSink;
use crate::genome::cgp::Wiring;
use crate::genome::learning::InheritanceMapping;
use crate::genome::routes::RouteEditError;
use crate::genome::vm_edit::VmEditError;

/// How far a learning edit reached (T25.F12 invariant 9): its one picked
/// target, or every member of the picked member's bundle the operator's
/// predicate admits (the broadcast coin).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Broadcast {
    One,
    Members,
}

impl Broadcast {
    /// Both reaches, in index order.
    pub const ALL: [Self; 2] = [Self::One, Self::Members];

    /// This reach's position in [`Self::ALL`].
    #[inline]
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::One => 0,
            Self::Members => 1,
        }
    }

    /// Stable string key used by telemetry and bench boundaries.
    #[inline]
    #[must_use]
    pub const fn as_key(self) -> &'static str {
        match self {
            Self::One => "one",
            Self::Members => "members",
        }
    }
}

/// Whether a mutation operator increases, decreases, or preserves genome complexity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ComplexityEffect {
    Increasing,
    Decreasing,
    Neutral,
}

impl ComplexityEffect {
    /// Returns true if this effect is `Decreasing`.
    #[must_use]
    pub const fn is_decreasing(self) -> bool {
        matches!(self, Self::Decreasing)
    }
}

/// How a creation operator draws its new bundle's member policies and
/// `credits` (T25.F08, T25.F12): `Uniform` one policy and one coin for every
/// member, `Randomized` a policy and a coin per member. Both draw the two
/// slots first; neither draws the pattern or the scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CreationForm {
    Uniform,
    Randomized,
}

impl CreationForm {
    /// Both forms, in index order.
    pub const ALL: [Self; 2] = [Self::Uniform, Self::Randomized];

    /// This form's position in [`Self::ALL`].
    #[inline]
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Uniform => 0,
            Self::Randomized => 1,
        }
    }

    /// Stable string key used by telemetry and bench boundaries.
    #[inline]
    #[must_use]
    pub const fn as_key(self) -> &'static str {
        match self {
            Self::Uniform => "uniform",
            Self::Randomized => "randomized",
        }
    }
}

/// Bundles created (T25.F11), counted by wiring ([`Wiring::index`]) and
/// creation form ([`CreationForm::index`]): one event's creations, an
/// operator's in a summary, or the run's.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BundleCreations([[u64; 2]; 3]);

impl BundleCreations {
    /// No creation.
    pub const ZERO: Self = Self([[0; 2]; 3]);

    /// Count one bundle created with `wiring` in `form`.
    pub const fn record(&mut self, wiring: Wiring, form: CreationForm) {
        self.0[wiring.index()][form.index()] += 1;
    }

    /// Add every count of `other`.
    pub fn merge(&mut self, other: &Self) {
        for (row, add) in self.0.iter_mut().zip(other.0) {
            for (count, add) in row.iter_mut().zip(add) {
                *count += add;
            }
        }
    }

    /// Whether every count is zero.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::ZERO
    }

    /// Every count with its wiring key ([`Wiring::KEYS`]) and form, wiring
    /// by wiring, each in form order.
    pub fn iter(&self) -> impl Iterator<Item = (&'static str, CreationForm, u64)> + '_ {
        Wiring::KEYS.iter().zip(&self.0).flat_map(|(&wiring, row)| {
            CreationForm::ALL
                .into_iter()
                .map(move |form| (wiring, form, row[form.index()]))
        })
    }
}

/// What one committed event did to bundles (T25.F11), reported by the
/// operator from the container's return values: the bundles it created by
/// wiring and creation form, the members it detached and the records it
/// removed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BundleEdits {
    pub created: BundleCreations,
    pub detached: u8,
    pub removed: u8,
}

impl BundleEdits {
    /// One member detach, which removed its record when it was the last.
    #[must_use]
    pub const fn detach(removed: bool) -> Self {
        Self {
            created: BundleCreations::ZERO,
            detached: 1,
            removed: removed as u8,
        }
    }

    /// A removal that took a record when `removed`.
    #[must_use]
    pub const fn removal(removed: bool) -> Self {
        Self {
            created: BundleCreations::ZERO,
            detached: 0,
            removed: removed as u8,
        }
    }

    /// One bundle created with `wiring` in `form` (a test expectation).
    #[cfg(test)]
    #[must_use]
    pub(crate) fn creation(wiring: Wiring, form: CreationForm) -> Self {
        let mut edits = Self::default();
        edits.created.record(wiring, form);
        edits
    }
}

/// Reason a mutation event was skipped.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum MutationSkipReason {
    ParseabilityViolation,
    NumericProposalRejected,
    NoApplicableTarget,
    /// The event left a Graph backend breaking a graph invariant
    /// (`validate_graph`, T25.F03); the draft was rolled back.
    GraphInvariantViolation,
}

/// A VM program edit the genome refused: every variant is
/// `NoApplicableTarget`, the reason mutation recorded at each edit site
/// before the edits moved to the genome (T30.F05).
impl From<VmEditError> for MutationSkipReason {
    fn from(_: VmEditError) -> Self {
        Self::NoApplicableTarget
    }
}

/// A route edit the genome refused: every variant is `NoApplicableTarget`,
/// as [`From<VmEditError>`] (T30.F05).
impl From<RouteEditError> for MutationSkipReason {
    fn from(_: RouteEditError) -> Self {
        Self::NoApplicableTarget
    }
}

impl MutationSkipReason {
    /// Stable string key used by transport/API boundaries.
    #[must_use]
    pub const fn as_key(self) -> &'static str {
        match self {
            Self::ParseabilityViolation => "ParseabilityViolation",
            Self::NumericProposalRejected => "NumericProposalRejected",
            Self::NoApplicableTarget => "NoApplicableTarget",
            Self::GraphInvariantViolation => "GraphInvariantViolation",
        }
    }
}

/// The class of the vote sink a born edge lands on (T11.F30): a kind's
/// `Drive` or one of its direction sinks. `AddGraphEdge` and `InputRef.Add`
/// report it at the push; the `drive_births` reading keys carrier outcomes
/// by it.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum BirthEdgeClass {
    Drive,
    Direction,
}

impl BirthEdgeClass {
    pub const ALL: [Self; 2] = [Self::Drive, Self::Direction];

    #[must_use]
    pub const fn as_key(self) -> &'static str {
        match self {
            Self::Drive => "drive",
            Self::Direction => "direction",
        }
    }

    /// The class of `sink`: `Drive` for a drive, `Direction` for a directed
    /// kind's direction sink, `None` for `Eat`, `Terminate` and `Decide`.
    #[must_use]
    pub const fn of_sink(sink: VoteSink) -> Option<Self> {
        match sink {
            VoteSink::Drive(_) => Some(Self::Drive),
            VoteSink::Directed(..) => Some(Self::Direction),
            VoteSink::Eat | VoteSink::Terminate | VoteSink::Decide => None,
        }
    }
}

/// What one committed event reports beside its reachability (T30.F10): the
/// class of the vote-sink edge an `AddGraphEdge` or a creation pushed
/// (T11.F30, T25.F11), how far a learning edit reached (T25.F12), what
/// the event did to bundles (T25.F11) and the node it added or removed
/// (T30.F11).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EventReport {
    /// The class of the vote-sink edge the event pushed.
    pub class: Option<BirthEdgeClass>,
    /// How far a learning edit (the fourteen operators of
    /// `mutation::graph::hebbian`) reached.
    pub broadcast: Option<Broadcast>,
    /// What the event did to bundles, from the container's return values.
    pub bundle_edits: BundleEdits,
    /// The node the event added, an index into the genome after it: the
    /// detour of `Topology.AddNode` and `Topology.SpliceNode`, or the Graph
    /// node that gained `Graph.AddInternalGraphNode`'s compute node. Only
    /// these three operators set it, so the added-node census counts them
    /// alone: the copy operators and `AddRouteTarget`'s detour leave it
    /// `None`.
    pub added_node: Option<usize>,
    /// The node `Topology.RemoveNode` removed, an index into the genome
    /// before the event; `None` for every other operator.
    pub removed_node: Option<usize>,
    /// Where every learnable of the genome after the event inherits from
    /// (T29.F01 invariant 5).
    pub inheritance: InheritanceMapping,
}

/// Whether a mutation target node is reachable from the mesh entry node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TargetReachability {
    Reachable,
    Unreachable,
    NotApplicable,
}
