//! The graph genome's edge container (T25.F01).
//!
//! The only code that edits a graph's compute nodes and edges. The
//! compute-node list and both `inputs` lists are newtypes that read as
//! slices; the sink list stores its wired sinks only and reads as the whole
//! catalog (T33.F03). None can be written from outside this module: every
//! edit goes through a primitive below, which returns the edit's inheritance
//! mapping ([`GraphMapping`], T29.F01) when it moves, copies, composes, drops
//! or invalidates a learnable. The container draws no random numbers.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::ops::Deref;

use super::bundle::{
    compose, plans, BirthCoordinate, Bundle, BundleBirth, BundleId, BundleSource, LearningSlot,
    Site, Wiring,
};
use super::edge::{EdgeRole, Membership};
use super::edge::{GraphEdge, GraphSource};
use super::{ComputeNodeKind, OutputSinkKind, FIXED_SINK_COUNT};
use crate::contracts::votes::VOTE_DIRECTION_COUNT;
use crate::contracts::{FieldSet, InputReference, SensorContext};
use crate::genome::learning::{Composed, GraphMapping, Origin, OriginRows};
use crate::genome::{BackendDef, Learning, MemberPolicy, NodeEditError, NodeGenome};

// ── Read-only list newtypes ─────────────────────────────────────────────────

macro_rules! read_only_list {
    ($(#[$meta:meta])* $name:ident, $item:ty) => {
        $(#[$meta])*
        #[derive(Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
        #[serde(transparent)]
        pub struct $name(Vec<$item>);

        read_only_list!(@reads $name, $item);
    };
    (@reads $name:ident, $item:ty) => {
        impl Deref for $name {
            type Target = [$item];

            #[inline]
            fn deref(&self) -> &[$item] {
                &self.0
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }

        impl<'a> IntoIterator for &'a $name {
            type Item = &'a $item;
            type IntoIter = std::slice::Iter<'a, $item>;

            #[inline]
            fn into_iter(self) -> Self::IntoIter {
                self.0.iter()
            }
        }

        // Compares with plain lists the way the `Vec` it replaced did.
        impl PartialEq<Vec<$item>> for $name {
            fn eq(&self, other: &Vec<$item>) -> bool {
                self.0 == *other
            }
        }

        impl PartialEq<[$item]> for $name {
            fn eq(&self, other: &[$item]) -> bool {
                self.0 == other
            }
        }
    };
}

read_only_list!(
    /// The ordered edges a compute node or sink reads. Order is semantic.
    EdgeList,
    GraphEdge
);
read_only_list!(
    /// A graph's compute nodes, in evaluation order.
    ComputeNodes,
    ComputeNode
);
/// A graph's output sinks: logically the fixed catalog, sink `i` of
/// [`OutputSinkKind::at_catalog_index`]`(i)`, of which only the wired sinks
/// (at least one edge) are stored (T33.F03). Every read sees the whole
/// catalog, an unwired sink as the empty record of its kind; JSON and
/// `Debug` print all [`FIXED_SINK_COUNT`] records. Built only by
/// [`CgpGraphBackendDef::new_with_fixed_outputs`]; deserializing any other
/// list than the catalog fails.
#[derive(Clone, serde::Deserialize)]
#[serde(try_from = "Vec<OutputSink>")]
pub struct OutputSinks {
    /// The wired records, strictly ascending by catalog index; each has an
    /// edge.
    records: Box<[OutputSink]>,
    /// Entry `i` is the position of catalog sink `i`'s record in `records`,
    /// [`UNWIRED`] when it has none.
    index: Box<[u8; FIXED_SINK_COUNT]>,
}

/// The index-table entry of an unwired sink.
const UNWIRED: u8 = u8::MAX;
// Every position fits below the sentinel.
const _: () = assert!(FIXED_SINK_COUNT < UNWIRED as usize);
// No node genome grows: the two boxes are the `Vec` they replaced.
const _: () = assert!(std::mem::size_of::<OutputSinks>() == 24);

/// The empty record of every catalog kind, in catalog order: what an unwired
/// sink reads as, shared by every graph.
static EMPTY_CATALOG: std::sync::LazyLock<Box<[OutputSink]>> = std::sync::LazyLock::new(|| {
    OutputSinkKind::catalog()
        .map(|kind| OutputSink::new(kind, Vec::new()))
        .collect()
});

#[allow(
    clippy::len_without_is_empty,
    reason = "the logical catalog is never empty"
)]
impl OutputSinks {
    /// The catalog with no sink wired.
    fn unwired() -> Self {
        Self::from_records(Vec::new())
    }

    /// The storage of `records`, wired and ascending by catalog index.
    fn from_records(records: Vec<OutputSink>) -> Self {
        let mut sinks = Self {
            records: records.into_boxed_slice(),
            index: Box::new([UNWIRED; FIXED_SINK_COUNT]),
        };
        sinks.reindex();
        sinks.debug_assert_storage();
        sinks
    }

    /// The number of catalog sinks, [`FIXED_SINK_COUNT`].
    #[inline]
    #[must_use]
    pub const fn len(&self) -> usize {
        FIXED_SINK_COUNT
    }

    /// The record of catalog sink `index`, its kind's empty record when it is
    /// unwired; `None` at or above [`FIXED_SINK_COUNT`].
    #[inline]
    #[must_use]
    pub fn get(&self, index: usize) -> Option<&OutputSink> {
        match *self.index.get(index)? {
            UNWIRED => Some(&EMPTY_CATALOG[index]),
            position => Some(&self.records[usize::from(position)]),
        }
    }

    /// Every catalog sink's record, in catalog order.
    #[inline]
    pub fn iter(&self) -> OutputSinksIter<'_> {
        OutputSinksIter {
            sinks: self,
            catalog: 0..FIXED_SINK_COUNT,
        }
    }

    /// The wired sinks, in catalog order, each with its catalog index.
    #[inline]
    pub fn wired(&self) -> impl ExactSizeIterator<Item = (usize, &OutputSink)> + '_ {
        self.records
            .iter()
            .map(|sink| (sink.kind.catalog_index(), sink))
    }

    /// The one sink edit (invariant 2): run `edit` on the inputs of catalog
    /// sink `index`, an unwired sink's starting empty; a sink that gains an
    /// edge is stored and one left without edges is dropped.
    fn edit<R>(&mut self, index: usize, edit: impl FnOnce(&mut Vec<GraphEdge>) -> R) -> R {
        let result = match self.index[index] {
            UNWIRED => {
                let mut inputs = Vec::new();
                let result = edit(&mut inputs);
                if !inputs.is_empty() {
                    let kind = OutputSinkKind::at_catalog_index(index).expect("a catalog sink");
                    let mut records = std::mem::take(&mut self.records).into_vec();
                    let at = records.partition_point(|sink| sink.kind.catalog_index() < index);
                    records.reserve_exact(1);
                    records.insert(at, OutputSink::new(kind, inputs));
                    self.records = records.into_boxed_slice();
                    self.reindex();
                }
                result
            }
            position => {
                let position = usize::from(position);
                let result = edit(&mut self.records[position].inputs.0);
                if self.records[position].inputs.is_empty() {
                    let mut records = std::mem::take(&mut self.records).into_vec();
                    records.remove(position);
                    self.records = records.into_boxed_slice();
                    self.reindex();
                }
                result
            }
        };
        self.debug_assert_storage();
        result
    }

    /// The stored records, for edits that change edges in place and never
    /// a sink's edge count.
    fn records_mut(&mut self) -> impl Iterator<Item = &mut OutputSink> {
        self.records.iter_mut()
    }

    /// Rebuild the index table from the records.
    fn reindex(&mut self) {
        self.index.fill(UNWIRED);
        for (position, sink) in self.records.iter().enumerate() {
            self.index[sink.kind.catalog_index()] =
                u8::try_from(position).expect("positions below the sentinel");
        }
    }

    /// Invariant 1: every stored record has an edge, the records are strictly
    /// ascending by catalog index, and the table names exactly the records at
    /// their positions.
    fn storage_holds(&self) -> bool {
        let wired = self.records.iter().all(|sink| !sink.inputs.is_empty());
        let ascending = self
            .records
            .windows(2)
            .all(|pair| pair[0].kind.catalog_index() < pair[1].kind.catalog_index());
        let named =
            self.records.iter().enumerate().all(|(position, sink)| {
                usize::from(self.index[sink.kind.catalog_index()]) == position
            }) && self.index.iter().filter(|&&at| at != UNWIRED).count() == self.records.len();
        wired && ascending && named
    }

    fn debug_assert_storage(&self) {
        debug_assert!(self.storage_holds(), "sparse sink storage (invariant 1)");
    }
}

impl std::ops::Index<usize> for OutputSinks {
    type Output = OutputSink;

    /// # Panics
    ///
    /// At or above [`FIXED_SINK_COUNT`].
    #[inline]
    fn index(&self, index: usize) -> &OutputSink {
        self.get(index).expect("a catalog sink index")
    }
}

/// Logical equality: the stored records decide it, the table follows them.
impl PartialEq for OutputSinks {
    fn eq(&self, other: &Self) -> bool {
        self.records == other.records
    }
}

impl fmt::Debug for OutputSinks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl<'a> IntoIterator for &'a OutputSinks {
    type Item = &'a OutputSink;
    type IntoIter = OutputSinksIter<'a>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// Every catalog sink's record in catalog order ([`OutputSinks::iter`]).
#[derive(Clone)]
pub struct OutputSinksIter<'a> {
    sinks: &'a OutputSinks,
    catalog: std::ops::Range<usize>,
}

impl<'a> Iterator for OutputSinksIter<'a> {
    type Item = &'a OutputSink;

    #[inline]
    fn next(&mut self) -> Option<&'a OutputSink> {
        self.catalog.next().map(|index| &self.sinks[index])
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.catalog.size_hint()
    }
}

impl DoubleEndedIterator for OutputSinksIter<'_> {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        self.catalog.next_back().map(|index| &self.sinks[index])
    }
}

impl ExactSizeIterator for OutputSinksIter<'_> {}

impl std::iter::FusedIterator for OutputSinksIter<'_> {}

impl serde::Serialize for OutputSinks {
    /// The whole catalog, as the dense list serialized.
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.iter())
    }
}

impl TryFrom<Vec<OutputSink>> for OutputSinks {
    type Error = String;

    /// Accepts exactly the fixed catalog: [`FIXED_SINK_COUNT`] sinks, each of
    /// its catalog kind; keeps the wired ones.
    fn try_from(sinks: Vec<OutputSink>) -> Result<Self, Self::Error> {
        let mismatch = |detail: String| {
            format!(
                "output sinks must be the fixed {FIXED_SINK_COUNT}-sink catalog in catalog order: \
                 {detail}"
            )
        };
        if sinks.len() != FIXED_SINK_COUNT {
            return Err(mismatch(format!("found {} sinks", sinks.len())));
        }
        for (index, (sink, kind)) in sinks.iter().zip(OutputSinkKind::catalog()).enumerate() {
            if sink.kind != kind {
                return Err(mismatch(format!(
                    "sink {index} is {:?}, the catalog's is {kind:?}",
                    sink.kind
                )));
            }
        }
        Ok(Self::from_records(
            sinks
                .into_iter()
                .filter(|sink| !sink.inputs.is_empty())
                .collect(),
        ))
    }
}

// ── Node and sink ───────────────────────────────────────────────────────────

/// A single compute node in the graph backend. Learning attributes live on
/// its input edges (T25.F06).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComputeNode {
    pub kind: ComputeNodeKind,
    pub inputs: EdgeList,
}

impl ComputeNode {
    #[must_use]
    pub fn new(kind: ComputeNodeKind, inputs: Vec<GraphEdge>) -> Self {
        Self {
            kind,
            inputs: EdgeList(inputs),
        }
    }
}

/// Fixed structural output — one per target slot.
/// Kind is NOT mutated; only inputs (edges) change via mutation.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OutputSink {
    pub kind: OutputSinkKind,
    pub inputs: EdgeList,
}

impl OutputSink {
    #[must_use]
    fn new(kind: OutputSinkKind, inputs: Vec<GraphEdge>) -> Self {
        Self {
            kind,
            inputs: EdgeList(inputs),
        }
    }
}

// ── Edge occurrences ────────────────────────────────────────────────────────

/// Which edge-bearing surface an edge belongs to. The derived order is the
/// canonical one: every compute surface, then every sink.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EdgeSurface {
    ComputeInput(usize),
    SinkInput(usize),
}

/// One edge: its surface and its index within that surface's inputs. The
/// derived order is canonical (`CgpGraphBackendDef::edge_sites`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EdgeOccurrence {
    pub surface: EdgeSurface,
    pub index: usize,
}

impl EdgeOccurrence {
    #[inline]
    #[must_use]
    pub const fn new(surface: EdgeSurface, index: usize) -> Self {
        Self { surface, index }
    }
}

/// Where an edge edit left the edge it changed (T25.F03, T25.F11): its
/// occurrence after the edit and, when the edit detached a bundle member
/// first, whether that detach removed the bundle (it was the last member).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EdgeEdit {
    pub occurrence: EdgeOccurrence,
    /// `Some(bundle_removed)` when the edit detached a member.
    pub detached: Option<bool>,
}

impl EdgeEdit {
    /// An edit on `occurrence` that detached nothing.
    #[must_use]
    pub const fn in_place(occurrence: EdgeOccurrence) -> Self {
        Self {
            occurrence,
            detached: None,
        }
    }
}

// ── The definition ──────────────────────────────────────────────────────────

/// CGP-style graph backend definition.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CgpGraphBackendDef {
    compute_nodes: ComputeNodes,
    /// Fixed set — structurally immutable. Only edges are evolvable.
    output_sinks: OutputSinks,
    /// Edge-bundle records (T25.F03), indexed by `BundleId`; omitted from JSON
    /// when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    bundles: Vec<Bundle>,
}

/// A handle on one edge through which its weight and learning change with
/// the seed rule of each write; its source changes through
/// [`CgpGraphBackendDef::retarget_edge`].
pub struct EdgeMut<'a> {
    def: &'a mut CgpGraphBackendDef,
    occurrence: EdgeOccurrence,
}

impl EdgeMut<'_> {
    /// The edge as it stands.
    #[must_use]
    pub fn edge(&self) -> GraphEdge {
        *self.def.edge_at(self.occurrence)
    }

    /// Set the edge's weight; it inherits nothing (`Fresh`).
    pub fn set_weight(&mut self, weight: f32) -> GraphMapping {
        let occurrence = self.occurrence;
        self.def
            .mapped(|def, map| {
                map.row_mut(occurrence.surface)[occurrence.index] = Origin::Fresh;
                def.edit_edge(occurrence, |edge| edge.own_weight = weight);
            })
            .1
    }

    /// Set or clear a lone edge's learning (T25.F06, T25.F12), the only
    /// writer; no seed change. A learning is in range (I1) and the edge may
    /// learn ([`CgpGraphBackendDef::can_learn`]).
    ///
    /// # Panics
    ///
    /// If the edge is a member.
    pub fn set_learning(&mut self, learning: Option<Learning>) {
        debug_assert!(
            learning.is_none_or(|learning| learning.in_range()),
            "set_learning: a learning is in range (I1)"
        );
        debug_assert!(
            learning.is_none() || self.def.can_learn(self.occurrence),
            "set_learning: a ClearSlot edge does not learn"
        );
        self.def.edit_edge(self.occurrence, |edge| {
            assert!(
                matches!(edge.role, EdgeRole::Lone(_)),
                "set_learning: the edge is lone"
            );
            edge.role = EdgeRole::Lone(learning);
        });
    }

    /// Set a member's policy (T25.F12), the only writer; no seed change. An
    /// override is in range (I1).
    pub fn set_policy(&mut self, policy: MemberPolicy) {
        debug_assert!(
            policy.stored().is_none_or(|learning| learning.in_range()),
            "set_policy: an override is in range (I1)"
        );
        self.edit_membership(|membership| membership.policy = policy);
    }

    /// Set whether a member's activity feeds its bundle's scale (T25.F12),
    /// the only writer; no seed change.
    pub fn set_credits(&mut self, credits: bool) {
        self.edit_membership(|membership| membership.credits = credits);
    }

    /// # Panics
    ///
    /// If the edge is not a member.
    fn edit_membership(&mut self, edit: impl FnOnce(&mut Membership)) {
        self.def
            .edit_edge(self.occurrence, |edge| match &mut edge.role {
                EdgeRole::Member(membership) => edit(membership),
                EdgeRole::Lone(_) => panic!("the edge is a member"),
            });
    }
}

/// A handle on one bundle's record.
pub struct BundleMut<'a> {
    def: &'a mut CgpGraphBackendDef,
    bundle: BundleId,
}

impl BundleMut<'_> {
    /// The record as it stands.
    #[must_use]
    pub fn bundle(&self) -> Bundle {
        self.def.bundles[self.bundle.index()]
    }

    /// Set the bundle's shared scale; it inherits nothing (`Fresh`).
    pub fn set_scale(&mut self, scale: f32) -> GraphMapping {
        let index = self.bundle.index();
        self.def
            .mapped(|def, map| {
                map.bundles[index] = Origin::Fresh;
                def.bundles[index].scale = scale;
            })
            .1
    }

    /// Set or clear one of the bundle's learning slots (T25.F12), the only
    /// writer; no seed change. A learning is in range (I1).
    pub fn set_slot(&mut self, slot: LearningSlot, learning: Option<Learning>) {
        debug_assert!(
            learning.is_none_or(|learning| learning.in_range()),
            "set_slot: a learning is in range (I1)"
        );
        *self.def.bundles[self.bundle.index()].slot_mut(slot) = learning;
    }
}

/// The graph invariant a genome breaks (T25.F03, design note §3, I2–I10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphInvariantViolation {
    /// I2: a compute-input edge carries a membership.
    MemberOnComputeInput,
    /// I3: a membership names no bundle.
    BundleIdOutOfRange,
    /// I3: more than `u16::MAX` bundles.
    TooManyBundles,
    /// I4, I8: a member does not fit its bundle's shape.
    MemberShape,
    /// I5: two members of one bundle share a coordinate.
    DuplicateMember,
    /// I6: a bundle has no member.
    EmptyBundle,
    /// I7: a bundle's offset is not below 8.
    OffsetOutOfRange,
    /// I7: a bundle's shape reference is not a ring (`Ring`) or does not
    /// declare the named pair (`DirectionPair`).
    ShapeReference,
    /// I10: a sink's members are not after its independent edges in
    /// `(BundleId, sub_idx)` order.
    SinkOrder,
    /// I1 (T25.F06, T25.F12): a stored learning (lone, `Own` or a bundle
    /// slot) is non-finite or out of range.
    PlasticityOutOfRange,
    /// T25.F06 invariant 2: a `ClearSlot` edge learns.
    IneligiblePlasticEdge,
}

/// Whether a graph holding `existing` bundle records can take `births` more
/// within the `u16::MAX` records validation admits (T25.F11 invariant 5):
/// the one capacity precheck of `add_bundle` and `NodeGenome::add_sensor`.
#[must_use]
pub(crate) const fn bundle_capacity_admits(existing: usize, births: usize) -> bool {
    existing.saturating_add(births) <= u16::MAX as usize
}

/// The field a member reads from its bundle's source: an input leaf's
/// sub-value or a memory slot; `None` for a compute-node source.
fn member_field(source: GraphSource) -> Option<u16> {
    match source {
        GraphSource::InputLeaf { sub_idx, .. } => Some(sub_idx),
        GraphSource::SharedMemory { slot, .. } => Some(u16::from(slot)),
        GraphSource::ComputeNode(_) => None,
    }
}

/// The index of a sink's first member among its `inputs`, their count when
/// it has none.
fn first_member(inputs: &[GraphEdge]) -> usize {
    inputs
        .iter()
        .position(|edge| edge.membership().is_some())
        .unwrap_or(inputs.len())
}

/// Whether `source` reads `bundle`'s source: the sensor's declaration, or
/// the memory bank of its `previous` flag.
fn reads_source(source: GraphSource, bundle: &Bundle) -> bool {
    match (source, bundle.source) {
        (GraphSource::InputLeaf { ref_idx, .. }, BundleSource::Sensor { ref_idx: at, .. }) => {
            ref_idx == at
        }
        (
            GraphSource::SharedMemory { previous, .. },
            BundleSource::Memory {
                previous: bank_previous,
            },
        ) => previous == bank_previous,
        _ => false,
    }
}

/// Check every graph invariant (I2–I10) of `node`'s graph against its input
/// references: at `GenomeFile::load` and in the mutation gate. A VM node
/// passes. Beyond the record-and-edge checks it adds what needs the
/// declarations: every bundle's source resolves to a field set its wiring
/// fits (`ShapeReference`), and every member reads a field of that set on
/// the site the wiring maps it to (`MemberShape`), resolved under
/// [`crate::contracts::SensorContext::WIDEST`] (T25.F11 invariant 4).
///
/// # Errors
///
/// The first invariant the graph breaks.
pub fn validate_graph(node: &NodeGenome) -> Result<(), GraphInvariantViolation> {
    let BackendDef::Graph(def) = &node.backend_def else {
        return Ok(());
    };
    def.check_local_invariants()?;
    let mut sets = Vec::with_capacity(def.bundles.len());
    for bundle in &def.bundles {
        match bundle.source.resolve(&node.input_refs) {
            Some(set) if bundle.wiring.fits(&set) => sets.push(set),
            _ => return Err(GraphInvariantViolation::ShapeReference),
        }
    }
    for (_, sink) in def.output_sinks.wired() {
        for edge in sink.inputs.iter() {
            let Some(Membership { bundle, .. }) = edge.membership() else {
                continue;
            };
            let record = &def.bundles[bundle.index()];
            let fits = reads_source(edge.source, record)
                && member_field(edge.source).is_some_and(|field| {
                    Site::of(sink.kind, &record.wiring).is_some_and(|site| {
                        record
                            .wiring
                            .pattern(&sets[bundle.index()], field, site)
                            .is_some()
                    })
                });
            if !fits {
                return Err(GraphInvariantViolation::MemberShape);
            }
        }
    }
    Ok(())
}

impl CgpGraphBackendDef {
    // ── Construction ────────────────────────────────────────────────────────

    /// Construct a new graph backend with the full fixed output catalog.
    /// All sinks start with empty edges (inert).
    #[must_use]
    pub fn new_with_fixed_outputs() -> Self {
        Self {
            compute_nodes: ComputeNodes::default(),
            output_sinks: OutputSinks::unwired(),
            bundles: Vec::new(),
        }
    }

    /// Replace the compute nodes with `compute_nodes`, exactly as given.
    #[must_use = "the builder returns the modified def"]
    pub fn with_compute_nodes(mut self, compute_nodes: Vec<ComputeNode>) -> Self {
        self.compute_nodes = ComputeNodes(compute_nodes);
        self
    }

    /// Replace the inputs of the catalog sink of `kind` with `inputs`, exactly
    /// as given; the sink keeps its kind and place, and empty inputs leave
    /// it unwired.
    ///
    /// # Panics
    ///
    /// If `kind` is outside the catalog.
    #[must_use = "the builder returns the modified def"]
    pub fn with_sink_inputs(mut self, kind: OutputSinkKind, inputs: Vec<GraphEdge>) -> Self {
        self.output_sinks
            .edit(kind.catalog_index(), |edges| *edges = inputs);
        self
    }

    // ── Reads ───────────────────────────────────────────────────────────────

    /// The compute nodes, in evaluation order.
    #[inline]
    #[must_use]
    pub fn compute_nodes(&self) -> &ComputeNodes {
        &self.compute_nodes
    }

    /// The output sinks, in catalog order.
    #[inline]
    #[must_use]
    pub fn output_sinks(&self) -> &OutputSinks {
        &self.output_sinks
    }

    /// The catalog sink of `kind`.
    ///
    /// # Panics
    ///
    /// If `kind` is outside the catalog.
    #[must_use]
    pub fn sink(&self, kind: OutputSinkKind) -> &OutputSink {
        &self.output_sinks[kind.catalog_index()]
    }

    /// The surface of the catalog sink of `kind`.
    ///
    /// # Panics
    ///
    /// If `kind` is outside the catalog.
    #[must_use]
    pub const fn sink_surface(&self, kind: OutputSinkKind) -> EdgeSurface {
        EdgeSurface::SinkInput(kind.catalog_index())
    }

    /// Every edge, in the canonical order of [`Self::edge_sites`].
    pub fn edges(&self) -> impl Iterator<Item = &GraphEdge> {
        self.compute_nodes
            .iter()
            .flat_map(|node| node.inputs.iter())
            .chain(
                self.output_sinks
                    .wired()
                    .flat_map(|(_, sink)| sink.inputs.iter()),
            )
    }

    /// Every edge occurrence in canonical order: compute inputs in node
    /// order, then sink inputs in catalog order. Random edge draws index
    /// this order, so it is part of every mutation draw stream.
    pub fn edge_sites(&self) -> impl Iterator<Item = EdgeOccurrence> + '_ {
        let compute = self.compute_nodes.iter().enumerate().flat_map(|(i, node)| {
            (0..node.inputs.len())
                .map(move |index| EdgeOccurrence::new(EdgeSurface::ComputeInput(i), index))
        });
        let sinks = self.output_sinks.wired().flat_map(|(i, sink)| {
            (0..sink.inputs.len())
                .map(move |index| EdgeOccurrence::new(EdgeSurface::SinkInput(i), index))
        });
        compute.chain(sinks)
    }

    /// The edges of `surface`.
    #[must_use]
    pub fn surface_edges(&self, surface: EdgeSurface) -> &EdgeList {
        match surface {
            EdgeSurface::ComputeInput(i) => &self.compute_nodes[i].inputs,
            EdgeSurface::SinkInput(i) => &self.output_sinks[i].inputs,
        }
    }

    /// The edge at `occurrence`.
    #[must_use]
    pub fn edge_at(&self, occurrence: EdgeOccurrence) -> &GraphEdge {
        &self.surface_edges(occurrence.surface)[occurrence.index]
    }

    /// Whether the lone edge at `occurrence` may carry learning (T25.F06
    /// invariant 2): every edge except one of a `ClearSlot` sink, whose sum
    /// is ignored. A member never sits on a `ClearSlot` sink.
    #[must_use]
    pub fn can_learn(&self, occurrence: EdgeOccurrence) -> bool {
        match occurrence.surface {
            EdgeSurface::ComputeInput(_) => true,
            EdgeSurface::SinkInput(i) => {
                !matches!(self.output_sinks[i].kind, OutputSinkKind::ClearSlot(_))
            }
        }
    }

    /// The edge-bundle records, indexed by `BundleId`.
    #[inline]
    #[must_use]
    pub fn bundles(&self) -> &[Bundle] {
        &self.bundles
    }

    /// Every edge-bundle record with its id, in `BundleId` order: a
    /// record's id is its slice position, which the graph keeps below
    /// `u16::MAX` (`add_bundle`), so callers never convert an index.
    pub fn indexed_bundles(
        &self,
    ) -> impl DoubleEndedIterator<Item = (BundleId, &Bundle)> + ExactSizeIterator + Clone + '_ {
        self.bundles.iter().enumerate().map(|(index, bundle)| {
            (
                BundleId(u16::try_from(index).expect("bundles below u16::MAX")),
                bundle,
            )
        })
    }

    /// The genomic weight of the edge at `occurrence`: its own weight when
    /// ungrouped, [`compose`]`(own_weight, scale, pattern)` for a member.
    #[must_use]
    pub fn genomic_weight(&self, occurrence: EdgeOccurrence, input_refs: &[InputReference]) -> f32 {
        let edge = self.edge_at(occurrence);
        match occurrence.surface {
            EdgeSurface::SinkInput(i) => {
                self.edge_weight(edge, self.output_sinks[i].kind, input_refs)
            }
            // A compute-input edge is never a member (I2).
            EdgeSurface::ComputeInput(_) => edge.own_weight,
        }
    }

    /// The genomic weight of `edge`, an edge of this graph on a sink of kind
    /// `sink`: its own weight when ungrouped, [`compose`]`(own_weight, scale,
    /// pattern)` for a member, the pattern taken at the member's field and
    /// the sink's direction (T25.F04: identical-source pair members on
    /// different sinks carry different patterns).
    #[must_use]
    pub fn edge_weight(
        &self,
        edge: &GraphEdge,
        sink: OutputSinkKind,
        input_refs: &[InputReference],
    ) -> f32 {
        match edge.membership() {
            None => edge.own_weight,
            Some(membership) => compose(
                edge.own_weight,
                self.bundles[membership.bundle.index()].scale,
                self.pattern_at(edge, sink, input_refs),
            ),
        }
    }

    /// The pattern of the edge at `occurrence`: its bundle's at the member's
    /// field and sink direction, 0 for an ungrouped edge (T25.F07).
    #[must_use]
    pub fn pattern(&self, occurrence: EdgeOccurrence, input_refs: &[InputReference]) -> f32 {
        if self.edge_at(occurrence).membership().is_none() {
            return 0.0;
        }
        self.member_pattern(occurrence, input_refs)
    }

    /// The pattern of the member at `occurrence` (its bundle's at the
    /// member's field and sink direction).
    pub(super) fn member_pattern(
        &self,
        occurrence: EdgeOccurrence,
        input_refs: &[InputReference],
    ) -> f32 {
        let EdgeSurface::SinkInput(sink) = occurrence.surface else {
            panic!("member_pattern: only a sink edge is a member");
        };
        self.pattern_at(
            self.edge_at(occurrence),
            self.output_sinks[sink].kind,
            input_refs,
        )
    }

    /// The pattern of member `edge` on a sink of kind `sink`: its bundle's
    /// wiring's at the member's coordinate (T25.F11 invariant 3), the one law
    /// for every member.
    ///
    /// # Panics
    ///
    /// If the member sits off its wiring's coordinates, a `MemberShape`
    /// violation no validated graph carries.
    fn pattern_at(
        &self,
        edge: &GraphEdge,
        sink: OutputSinkKind,
        input_refs: &[InputReference],
    ) -> f32 {
        let Membership { bundle, .. } = edge.membership().expect("pattern_at: a member");
        let record = &self.bundles[bundle.index()];
        record
            .source
            .resolve(input_refs)
            .zip(member_field(edge.source))
            .zip(Site::of(sink, &record.wiring))
            .and_then(|((set, field), site)| record.wiring.pattern(&set, field, site))
            .expect("pattern_at: a member on its wiring's coordinates (MemberShape)")
    }

    /// The site of the member at `occurrence` under its bundle's wiring;
    /// `None` for an ungrouped edge or a member off its wiring's sinks (a
    /// broken genome).
    #[must_use]
    pub fn site_of(&self, occurrence: EdgeOccurrence) -> Option<Site> {
        let EdgeSurface::SinkInput(sink) = occurrence.surface else {
            return None;
        };
        let Membership { bundle, .. } = self.edge_at(occurrence).membership()?;
        Site::of(
            self.output_sinks[sink].kind,
            &self.bundles[bundle.index()].wiring,
        )
    }

    /// The genomic weight of every sink edge in catalog-sink then edge order
    /// (the sink half of [`Self::edge_sites`]): the runtime weight table of
    /// this graph (T25.F03, T33.F02). A sink's weights are the next
    /// `inputs.len()` entries; empty when no sink has an edge.
    #[must_use]
    pub fn sink_weight_table(&self, input_refs: &[InputReference]) -> Box<[f32]> {
        self.output_sinks
            .wired()
            .flat_map(|(_, entry)| {
                entry
                    .inputs
                    .iter()
                    .map(|edge| self.edge_weight(edge, entry.kind, input_refs))
            })
            .collect()
    }

    /// Whether a visit to this graph enters evaluation and the effects pass.
    ///
    /// True with at least one compute node, and true for a zero-compute graph
    /// with a wired output sink (a bundle's members wire their sinks). A graph
    /// with neither computes nothing and applies nothing, so its visit is
    /// free. Derived from the genome on every visit and stored nowhere.
    #[must_use]
    pub fn enters_visit(&self) -> bool {
        !self.compute_nodes.is_empty() || !self.output_sinks.records.is_empty()
    }

    /// Run `edit` beside an inheritance mapping that starts with every
    /// learnable keeping its identity, returning its result and the mapping.
    fn mapped<R>(
        &mut self,
        edit: impl FnOnce(&mut Self, &mut OriginRows) -> R,
    ) -> (R, GraphMapping) {
        let mut map = OriginRows::identity(self);
        let result = edit(self, &mut map);
        (result, GraphMapping::Rows(map))
    }

    // ── Compute-node primitives ─────────────────────────────────────────────

    /// Append `node` without repairing indices: existing dangling sources
    /// keep their behavior when their index becomes addressable. Its edges
    /// inherit nothing.
    pub fn append_compute_node(&mut self, node: ComputeNode) -> GraphMapping {
        self.mapped(|def, map| def.append_compute_node_in(node, map))
            .1
    }

    fn append_compute_node_in(&mut self, node: ComputeNode, map: &mut OriginRows) {
        map.compute.push(vec![Origin::Fresh; node.inputs.len()]);
        self.compute_nodes.0.push(node);
    }

    /// Remove the compute node at `idx`, dropping its edges' learnables.
    /// Remaps `GraphSource::ComputeNode` indices across both edge
    /// containers: edges pointing to the removed node get
    /// `ComputeNode(u16::MAX)` and inherit nothing; edges pointing above it
    /// are decremented.
    pub fn remove_compute_node(&mut self, idx: usize) -> GraphMapping {
        self.mapped(|def, map| def.remove_compute_node_in(idx, map))
            .1
    }

    fn remove_compute_node_in(&mut self, idx: usize, map: &mut OriginRows) {
        debug_assert!(
            idx < self.compute_nodes.len(),
            "remove_compute_node: idx {} out of bounds (len {})",
            idx,
            self.compute_nodes.len()
        );
        self.compute_nodes.0.remove(idx);
        map.compute.remove(idx);
        let read_removed = GraphSource::ComputeNode(idx as u16);
        let refresh = |inputs: &EdgeList, origins: &mut Vec<Origin>| {
            for (edge, origin) in inputs.iter().zip(origins) {
                if edge.source == read_removed {
                    *origin = Origin::Fresh;
                }
            }
        };
        for (node, origins) in self.compute_nodes.iter().zip(&mut map.compute) {
            refresh(&node.inputs, origins);
        }
        for (i, sink) in self.output_sinks.wired() {
            refresh(&sink.inputs, &mut map.sinks[i]);
        }
        let removed = idx as u16;
        self.remap_compute_sources(|src_idx| {
            if src_idx == removed {
                u16::MAX
            } else if src_idx > removed {
                src_idx - 1
            } else {
                src_idx
            }
        });
    }

    /// Insert `node` at compute index `idx`, the inverse of
    /// [`Self::remove_compute_node`]. Every `GraphSource::ComputeNode(i)`
    /// reference at or above `idx`, across both edge-bearing surfaces
    /// (including edges belonging to `node` itself, resolved by the caller
    /// before insertion), is incremented by one so every surviving edge keeps
    /// pointing at the same logical node after the shift. The new node's
    /// edges inherit nothing.
    pub fn insert_compute_node(&mut self, idx: usize, node: ComputeNode) -> GraphMapping {
        self.mapped(|def, map| def.insert_compute_node_in(idx, node, map))
            .1
    }

    fn insert_compute_node_in(&mut self, idx: usize, node: ComputeNode, map: &mut OriginRows) {
        debug_assert!(
            idx <= self.compute_nodes.len(),
            "insert_compute_node: idx {} out of bounds (len {})",
            idx,
            self.compute_nodes.len()
        );
        let at = idx as u16;
        self.remap_compute_sources(|src_idx| {
            // `u16::MAX` is `remove_compute_node`'s dangling-reference
            // sentinel, never a real index; leave it alone rather than
            // overflow.
            if src_idx != u16::MAX && src_idx >= at {
                src_idx + 1
            } else {
                src_idx
            }
        });
        map.compute
            .insert(idx, vec![Origin::Fresh; node.inputs.len()]);
        self.compute_nodes.0.insert(idx, node);
    }

    /// Duplicate the compute nodes at `sources`, inserting each copy directly
    /// after its original so the copy reads every source in the same
    /// evaluation phase its original reads: a source below the original stays
    /// below the copy and is read from this visit, a source at or above it
    /// stays above and is read from the last committed outputs
    /// (`runtime/cgp/sources.rs`, T11.F06). The `i`-th source ends at index
    /// `sources[i] + i` and its copy at `sources[i] + i + 1`; each copy's
    /// edges copy their original's learnables.
    ///
    /// An edge from one duplicated node to another, including a self-edge,
    /// points at the corresponding copy, so the duplicated set's internal
    /// wiring and per-node state are its own. Every other reference, in the
    /// copies and across both edge-bearing surfaces, is remapped to its
    /// shifted index, so no surviving edge changes what it reads.
    ///
    /// `sources` must be strictly ascending and in range; callers must keep
    /// `compute_nodes().len() + sources.len()` within `u16::MAX`.
    pub fn duplicate_compute_nodes(&mut self, sources: &[usize]) -> GraphMapping {
        self.mapped(|def, map| def.duplicate_compute_nodes_in(sources, map))
            .1
    }

    fn duplicate_compute_nodes_in(&mut self, sources: &[usize], map: &mut OriginRows) {
        let old_len = self.compute_nodes.len();
        debug_assert!(
            sources.windows(2).all(|pair| pair[0] < pair[1])
                && sources.last().is_none_or(|&last| last < old_len),
            "duplicate_compute_nodes: sources must be strictly ascending and in range"
        );
        let originals: Vec<ComputeNode> = sources
            .iter()
            .map(|&idx| self.compute_nodes[idx].clone())
            .collect();
        // A surviving reference moves up by the number of duplicated nodes
        // below it. Out-of-range indices, including `remove_compute_node`'s
        // `u16::MAX` sentinel, are left alone.
        let shift = |src_idx: u16| {
            if (src_idx as usize) >= old_len {
                src_idx
            } else {
                src_idx + sources.partition_point(|&c| c < src_idx as usize) as u16
            }
        };
        for &source in sources.iter().rev() {
            let copy = map.compute[source]
                .iter()
                .cloned()
                .map(Origin::copied)
                .collect();
            map.compute.insert(source + 1, copy);
        }
        self.remap_compute_sources(shift);
        for (i, mut copy) in originals.into_iter().enumerate().rev() {
            for edge in &mut copy.inputs.0 {
                if let GraphSource::ComputeNode(ref mut src_idx) = edge.source {
                    *src_idx = match sources.binary_search(&(*src_idx as usize)) {
                        Ok(position) => (sources[position] + position + 1) as u16,
                        Err(_) => shift(*src_idx),
                    };
                }
            }
            self.compute_nodes.0.insert(sources[i] + 1, copy);
        }
    }

    /// Set the kind of compute node `idx`. No learnable moves.
    pub fn set_compute_kind(&mut self, idx: usize, kind: ComputeNodeKind) {
        self.compute_nodes.0[idx].kind = kind;
    }

    // ── Edge primitives ─────────────────────────────────────────────────────

    /// Add `edge` to `surface`, inheriting nothing: appended on a compute
    /// surface, at the end of the independent prefix on a sink (I10).
    pub fn push_edge(&mut self, surface: EdgeSurface, edge: GraphEdge) -> GraphMapping {
        self.mapped(|def, map| def.push_edge_in(surface, edge, map))
            .1
    }

    fn push_edge_in(&mut self, surface: EdgeSurface, edge: GraphEdge, map: &mut OriginRows) {
        match surface {
            EdgeSurface::ComputeInput(i) => {
                self.compute_nodes.0[i].inputs.0.push(edge);
                map.row_mut(surface).push(Origin::Fresh);
            }
            EdgeSurface::SinkInput(i) => {
                debug_assert!(
                    edge.membership().is_none(),
                    "push_edge adds an ungrouped edge"
                );
                debug_assert!(
                    edge.stored_learning().is_none()
                        || !matches!(self.output_sinks[i].kind, OutputSinkKind::ClearSlot(_)),
                    "a ClearSlot edge never learns"
                );
                let at = self.output_sinks.edit(i, |inputs| {
                    let at = first_member(inputs);
                    inputs.insert(at, edge);
                    at
                });
                map.row_mut(surface).insert(at, Origin::Fresh);
            }
        }
        self.debug_assert_bundles();
    }

    /// Remove the edge at `occurrence` with its learnable; a bundle's last
    /// member takes its record along. Returns whether a record was removed.
    pub fn remove_edge(&mut self, occurrence: EdgeOccurrence) -> (bool, GraphMapping) {
        self.mapped(|def, map| {
            let EdgeOccurrence { surface, index } = occurrence;
            let mut record_removed = false;
            map.row_mut(surface).remove(index);
            match surface {
                EdgeSurface::ComputeInput(i) => {
                    def.compute_nodes.0[i].inputs.0.remove(index);
                }
                EdgeSurface::SinkInput(i) => {
                    let removed = def.output_sinks.edit(i, |inputs| inputs.remove(index));
                    if let Some(Membership { bundle, .. }) = removed.membership() {
                        if def.members(bundle).next().is_none() {
                            def.drop_bundle_record(bundle, map);
                            record_removed = true;
                        }
                    }
                }
            }
            def.debug_assert_bundles();
            record_removed
        })
    }

    /// Append copies of compute node `from`'s edges, each copying its
    /// original's learnable, to compute node `to`.
    pub fn copy_edges(&mut self, from: usize, to: usize) -> GraphMapping {
        self.mapped(|def, map| {
            let copied = def.compute_nodes[from].inputs.0.clone();
            def.compute_nodes.0[to].inputs.0.extend(copied);
            let copied: Vec<Origin> = map.compute[from]
                .iter()
                .cloned()
                .map(Origin::copied)
                .collect();
            map.compute[to].extend(copied);
        })
        .1
    }

    /// Split the edge at `occurrence` with `identity`, an identity node with
    /// no inputs: a member is detached first ([`Self::detach_at`] at its
    /// pattern under `input_refs`), since the split rewires its source; then
    /// the identity node reads the edge's source at weight 1.0 and the edge
    /// reads the identity node, keeping its weight and learnable. A compute
    /// consumer gets the identity node inserted at its own index
    /// ([`Self::insert_compute_node`]), so evaluation order is preserved; a
    /// sink consumer gets it appended. The identity node's edge inherits
    /// nothing. Returns where the split edge ended (a compute consumer's
    /// edge one node later) and what the detach did.
    pub fn split_edge(
        &mut self,
        occurrence: EdgeOccurrence,
        mut identity: ComputeNode,
        input_refs: &[InputReference],
    ) -> (EdgeEdit, GraphMapping) {
        debug_assert!(
            identity.inputs.is_empty(),
            "split_edge: the identity node arrives without inputs"
        );
        self.mapped(|def, map| {
            let mut edit = def.detach_member(occurrence, input_refs, map);
            let EdgeOccurrence { surface, index } = edit.occurrence;
            match surface {
                EdgeSurface::ComputeInput(consumer) => {
                    // Insert first so the index remap (which also shifts the
                    // consumer's source in place when it targets a node at or
                    // above `consumer`, a self-loop included) runs before the
                    // identity node's input is read back.
                    def.insert_compute_node_in(consumer, identity, map);
                    let shifted = consumer + 1;
                    let source = def.compute_nodes[shifted].inputs[index].source;
                    def.push_edge_in(
                        EdgeSurface::ComputeInput(consumer),
                        GraphEdge::new(source, 1.0),
                        map,
                    );
                    def.compute_nodes.0[shifted].inputs.0[index].source =
                        GraphSource::ComputeNode(consumer as u16);
                    edit.occurrence =
                        EdgeOccurrence::new(EdgeSurface::ComputeInput(shifted), index);
                }
                EdgeSurface::SinkInput(sink) => {
                    let new_idx = def.compute_nodes.len() as u16;
                    let source = def.output_sinks[sink].inputs[index].source;
                    identity.inputs.0.push(GraphEdge::new(source, 1.0));
                    def.append_compute_node_in(identity, map);
                    def.edit_edge(edit.occurrence, |edge| {
                        edge.source = GraphSource::ComputeNode(new_idx);
                    });
                }
            }
            edit
        })
    }

    /// Point the edge at `occurrence` at `source`. A same-source write
    /// changes nothing; a changed source detaches a member first
    /// ([`Self::detach_at`] at its pattern under `input_refs`), so it keeps
    /// its genomic weight and leaves its bundle, and the edge inherits
    /// nothing. Returns where the edge ended and what the detach did.
    pub fn retarget_edge(
        &mut self,
        occurrence: EdgeOccurrence,
        source: GraphSource,
        input_refs: &[InputReference],
    ) -> (EdgeEdit, GraphMapping) {
        if self.edge_at(occurrence).source == source {
            return (EdgeEdit::in_place(occurrence), GraphMapping::Identity);
        }
        self.mapped(|def, map| {
            let edit = def.detach_member(occurrence, input_refs, map);
            def.edit_edge(edit.occurrence, |edge| edge.source = source);
            map.row_mut(edit.occurrence.surface)[edit.occurrence.index] = Origin::Fresh;
            edit
        })
    }

    /// Detach the edge at `occurrence` when it is a bundle member, at its
    /// pattern under `input_refs`; an ungrouped edge stays in place.
    fn detach_member(
        &mut self,
        occurrence: EdgeOccurrence,
        input_refs: &[InputReference],
        map: &mut OriginRows,
    ) -> EdgeEdit {
        if self.edge_at(occurrence).membership().is_none() {
            return EdgeEdit::in_place(occurrence);
        }
        let pattern = self.member_pattern(occurrence, input_refs);
        let (occurrence, removed) = self.detach_at_in(occurrence, pattern, map);
        EdgeEdit {
            occurrence,
            detached: Some(removed),
        }
    }

    /// A handle for changing the weight or learning of the edge at `occurrence`.
    pub fn edge_mut(&mut self, occurrence: EdgeOccurrence) -> EdgeMut<'_> {
        EdgeMut {
            def: self,
            occurrence,
        }
    }

    // ── Input-reference primitives ──────────────────────────────────────────

    /// After the input reference at `removed_ref_idx` is pruned, decrement
    /// every higher `InputLeaf.ref_idx` and bundle source. `Prune`
    /// removes only an index nothing addresses (`prunable_indices`), so no
    /// edge or bundle is removed and the seeds are untouched.
    pub fn reindex_input_refs_after_removal(&mut self, removed_ref_idx: u16) {
        for bundle in &mut self.bundles {
            if let BundleSource::Sensor { ref_idx, .. } = &mut bundle.source {
                debug_assert_ne!(
                    *ref_idx, removed_ref_idx,
                    "a pruned input reference is the source of no bundle"
                );
                if *ref_idx > removed_ref_idx {
                    *ref_idx -= 1;
                }
            }
        }
        self.for_each_edge_mut(|edge| {
            if let GraphSource::InputLeaf { ref_idx, .. } = &mut edge.source {
                debug_assert_ne!(
                    *ref_idx, removed_ref_idx,
                    "a pruned input reference is addressed by no edge"
                );
                if *ref_idx > removed_ref_idx {
                    *ref_idx -= 1;
                }
            }
        });
    }

    /// Point input leaves elsewhere on an observation copy: every
    /// `InputLeaf { ref_idx, sub_idx }` for which `redirect` returns
    /// `Some(new)` reads `input_refs[new]` instead. No seed change and no
    /// check; such a copy never re-enters mutation or validation.
    pub fn redirect_leaf_reads(&mut self, mut redirect: impl FnMut(u16, u16) -> Option<u16>) {
        self.for_each_edge_mut(|edge| {
            if let GraphSource::InputLeaf { ref_idx, sub_idx } = &mut edge.source {
                if let Some(new) = redirect(*ref_idx, *sub_idx) {
                    *ref_idx = new;
                }
            }
        });
    }

    // ── Bundle primitives (T25.F03, T25.F11) ─────────────────────────────────

    /// The catalog index of the sink `site` names under `wiring`; `None` for
    /// a site the wiring has no sink for ([`Site::sink`]).
    fn site_sink(wiring: &Wiring, site: Site) -> Option<usize> {
        site.sink(wiring).map(OutputSinkKind::catalog_index)
    }

    /// Every member of `bundle`, in canonical edge order.
    pub fn members(&self, bundle: BundleId) -> impl Iterator<Item = EdgeOccurrence> + '_ {
        self.output_sinks.wired().flat_map(move |(sink, entry)| {
            entry
                .inputs
                .iter()
                .enumerate()
                .filter(move |(_, edge)| edge.is_member_of(bundle))
                .map(move |(index, _)| EdgeOccurrence::new(EdgeSurface::SinkInput(sink), index))
        })
    }

    /// The birth coordinates of `bundle` with their members (T30.F01,
    /// T30.F14): every coordinate its wiring materializes on its field set
    /// ([`Wiring::coordinates`]) under the reader's `context`, none when the
    /// source no longer resolves. Each carries the location of the first
    /// member of `bundle`, in [`Self::members`] order, that reads its field
    /// on its site; none for a hole.
    #[must_use]
    pub fn birth_coordinates(
        &self,
        bundle: BundleId,
        input_refs: &[InputReference],
        context: &SensorContext,
    ) -> Vec<BirthCoordinate> {
        let record = &self.bundles[bundle.index()];
        let births = record
            .source
            .resolve_in(input_refs, context)
            .map(|set| record.wiring.coordinates(&set))
            .unwrap_or_default();
        let mut members: HashMap<(u16, Site), EdgeOccurrence> = HashMap::new();
        for member in self.members(bundle) {
            let edge = self.edge_at(member);
            let coordinate = reads_source(edge.source, record)
                .then(|| member_field(edge.source))
                .flatten()
                .zip(self.site_of(member));
            if let Some(coordinate) = coordinate {
                members.entry(coordinate).or_insert(member);
            }
        }
        births
            .into_iter()
            .map(|(field, site)| BirthCoordinate {
                field,
                site,
                member: members.get(&(field, site)).copied(),
            })
            .collect()
    }

    /// Build one bundle reading `source`, whose field set the node resolved
    /// to `set`, with `birth`'s wiring and scale: every coordinate of the set
    /// under the wiring ([`Wiring::coordinates`]) one member at own weight 0,
    /// static, scope `Edge`, no seed, in one edit (T25.F11 invariant 5).
    /// The genome's primitive: callers go through `NodeGenome::add_bundle`
    /// or `add_sensor`, which resolve `set` from the node's declarations.
    ///
    /// # Errors
    ///
    /// The wiring is not admissible for `set` ([`plans`]) or the graph holds
    /// `u16::MAX` records; nothing is written.
    pub(in crate::genome) fn add_bundle(
        &mut self,
        source: BundleSource,
        set: FieldSet,
        birth: BundleBirth,
    ) -> Result<(BundleId, GraphMapping), NodeEditError> {
        if !plans(&set).contains(&birth.wiring) {
            return Err(NodeEditError::Inadmissible);
        }
        if !bundle_capacity_admits(self.bundles.len(), 1) {
            return Err(NodeEditError::BundleCapacity);
        }
        Ok(self.mapped(|def, map| {
            let id = BundleId(u16::try_from(def.bundles.len()).expect("bundles below u16::MAX"));
            let mut record = Bundle::new(source, birth.wiring);
            record.scale = birth.scale;
            def.bundles.push(record);
            map.bundles.push(Origin::Fresh);
            let members = birth
                .wiring
                .coordinates(&set)
                .into_iter()
                .map(|(field, site)| (Self::new_member(id, source, field), site, Origin::Fresh))
                .collect();
            def.insert_members(members, map);
            def.debug_assert_bundles();
            id
        }))
    }

    fn new_member(bundle: BundleId, source: BundleSource, field: u16) -> GraphEdge {
        let source = match source {
            BundleSource::Sensor { ref_idx, .. } => GraphSource::InputLeaf {
                ref_idx,
                sub_idx: field,
            },
            BundleSource::Memory { previous } => GraphSource::SharedMemory {
                slot: u8::try_from(field).expect("a memory slot below 16"),
                previous,
            },
        };
        GraphEdge {
            source,
            own_weight: 0.0,
            role: EdgeRole::Member(Membership {
                bundle,
                policy: MemberPolicy::Static,
                credits: false,
            }),
        }
    }

    /// Remove `bundle`'s record and every member, renumbering every higher
    /// `BundleId`. Returns the number of members removed.
    pub fn remove_bundle(&mut self, bundle: BundleId) -> (usize, GraphMapping) {
        self.mapped(|def, map| {
            let removed = def.take_members(bundle, map).len();
            def.drop_bundle_record(bundle, map);
            def.debug_assert_bundles();
            removed
        })
    }

    /// Rewire `bundle` to `wiring` (`ShiftBundleOffset`, `RetargetBundle`):
    /// every member leaves its sink and is re-inserted at its new site in
    /// the I10 position, keeping its own weight and seed, by coordinate
    /// (T25.F11 invariant 4): a `Plain` member stays on `Sink`; a `Ring`
    /// member on cell `c` moves to `(c + offset) mod 8`; a `DirectionPair`
    /// member on direction `d` moves to `(d + offset − old offset) mod 8`
    /// and a fact stays on the drive; holes are preserved.
    ///
    /// # Panics
    ///
    /// If `wiring` is of another variant than the bundle's, a geometric
    /// offset is not below 8.
    pub fn relocate_bundle(&mut self, bundle: BundleId, wiring: Wiring) -> GraphMapping {
        self.mapped(|def, map| def.relocate_bundle_in(bundle, wiring, map))
            .1
    }

    fn relocate_bundle_in(&mut self, bundle: BundleId, wiring: Wiring, map: &mut OriginRows) {
        let n = VOTE_DIRECTION_COUNT;
        let old = self.bundles[bundle.index()].wiring;
        assert!(
            std::mem::discriminant(&old) == std::mem::discriminant(&wiring),
            "relocate_bundle: a rewiring keeps the wiring variant"
        );
        assert!(
            wiring.offset().is_none_or(|offset| offset < n),
            "relocate_bundle: offset below 8"
        );
        let moved = self.take_members(bundle, map);
        self.bundles[bundle.index()].wiring = wiring;
        let moved = moved.into_iter().map(|(edge, site, inherited)| {
            let site = match (wiring, site) {
                (Wiring::Ring { offset, .. }, Site::Direction(_)) => {
                    let field = member_field(edge.source).expect("a member reads a field");
                    let field = u8::try_from(field % u16::from(n)).expect("below 8");
                    Site::Direction((field + offset) % n)
                }
                (Wiring::DirectionPair { offset, .. }, Site::Direction(d)) => {
                    let old_offset = old.offset().expect("a geometric wiring");
                    Site::Direction((d + n - old_offset + offset) % n)
                }
                (_, site) => site,
            };
            (edge, site, inherited)
        });
        self.insert_members(moved.collect(), map);
        self.debug_assert_bundles();
    }

    /// Detach the member at `occurrence` with its bundle's `pattern` there
    /// (T25.F11 invariant 4, the one member law): its own weight becomes its
    /// genomic weight `compose(own, scale, pattern)`, bitwise, its seed
    /// composes (T25.F07 invariant 6), its membership is cleared and it
    /// moves to the end of its sink's independent prefix. Detaching a
    /// bundle's last member removes the bundle. Returns the edge's new
    /// occurrence and whether the bundle was removed.
    pub fn detach_at(
        &mut self,
        occurrence: EdgeOccurrence,
        pattern: f32,
    ) -> (EdgeOccurrence, bool, GraphMapping) {
        let ((at, removed), map) =
            self.mapped(|def, map| def.detach_at_in(occurrence, pattern, map));
        (at, removed, map)
    }

    fn detach_at_in(
        &mut self,
        occurrence: EdgeOccurrence,
        pattern: f32,
        map: &mut OriginRows,
    ) -> (EdgeOccurrence, bool) {
        let EdgeSurface::SinkInput(sink) = occurrence.surface else {
            panic!("detach_at: only a sink edge is a member");
        };
        let bundles = &self.bundles;
        let (at, bundle) = self.output_sinks.edit(sink, |inputs| {
            let mut edge = inputs.remove(occurrence.index);
            let modifier = map.row_mut(occurrence.surface).remove(occurrence.index);
            let Membership { bundle, policy, .. } =
                edge.membership().expect("detach_at: the edge is a member");
            let record = &bundles[bundle.index()];
            // The composed origin (T25.F07 invariant 6): what the detached
            // edge weighed at the parent, from the edge's and the bundle's
            // inherited values, each falling back to its genomic value; no
            // flag read and no clamp (the learned state clamps at
            // construction).
            let scale_origin = map.bundles[bundle.index()].clone();
            let inherited = if modifier == Origin::Fresh && scale_origin == Origin::Fresh {
                Origin::Fresh
            } else {
                Origin::Compose(Box::new(Composed {
                    modifier,
                    scale: scale_origin,
                    modifier_genomic: edge.own_weight,
                    scale_genomic: record.scale,
                    pattern,
                }))
            };
            edge.own_weight = compose(edge.own_weight, record.scale, pattern);
            // The detach table (T25.F12 invariant 8): the member's effective
            // learning becomes its lone learning; `credits` is dropped.
            edge.role = EdgeRole::Lone(policy.effective(record.member_default));
            let at = first_member(inputs);
            inputs.insert(at, edge);
            map.row_mut(occurrence.surface).insert(at, inherited);
            (at, bundle)
        });
        let removed = self.members(bundle).next().is_none();
        if removed {
            self.drop_bundle_record(bundle, map);
        }
        self.debug_assert_bundles();
        (
            EdgeOccurrence::new(EdgeSurface::SinkInput(sink), at),
            removed,
        )
    }

    /// Make nothing learn (T25.F12 invariant 4): every lone edge static,
    /// every member `Static` and both slots of every bundle absent; no seed
    /// change.
    pub fn clear_learning(&mut self) {
        self.for_each_edge_mut(|edge| match &mut edge.role {
            EdgeRole::Lone(learning) => *learning = None,
            EdgeRole::Member(membership) => membership.policy = MemberPolicy::Static,
        });
        for bundle in &mut self.bundles {
            bundle.scale_learning = None;
            bundle.member_default = None;
        }
    }

    /// A handle for changing `bundle`'s record.
    pub fn bundle_mut(&mut self, bundle: BundleId) -> BundleMut<'_> {
        BundleMut { def: self, bundle }
    }

    /// The I10 sort key of a member: `(BundleId, field)`, unique within a
    /// sink (a wiring puts each field of a bundle on a sink at most once);
    /// a compute-node source keys `u16::MAX`.
    fn member_key(edge: &GraphEdge) -> Option<(BundleId, u16)> {
        let Membership { bundle, .. } = edge.membership()?;
        Some((bundle, member_field(edge.source).unwrap_or(u16::MAX)))
    }

    /// Insert `members`, each an edge with the site its bundle's wiring puts
    /// it on and its origin, in the I10 position: grouped by sink, ordered by
    /// [`Self::member_key`] (equal keys in batch order) and merged into the
    /// sink's run in one pass over its edges and origin row, each after the
    /// existing members whose key is not greater. The result is that of
    /// inserting the members one at a time in batch order.
    fn insert_members(&mut self, members: Vec<(GraphEdge, Site, Origin)>, map: &mut OriginRows) {
        let mut by_sink: BTreeMap<usize, Vec<(GraphEdge, Origin)>> = BTreeMap::new();
        for (edge, site, origin) in members {
            let (bundle, _) = Self::member_key(&edge).expect("a member");
            let sink = Self::site_sink(&self.bundles[bundle.index()].wiring, site)
                .expect("a member's site is one its bundle's wiring names");
            by_sink.entry(sink).or_default().push((edge, origin));
        }
        for (sink, mut batch) in by_sink {
            // Stable, so equal keys keep their batch order.
            batch.sort_by_key(|(edge, _)| Self::member_key(edge));
            let row = map.row_mut(EdgeSurface::SinkInput(sink));
            self.output_sinks.edit(sink, |inputs| {
                let existing = std::mem::take(inputs);
                let existing_origins = std::mem::take(row);
                debug_assert_eq!(
                    existing.len(),
                    existing_origins.len(),
                    "one origin per sink edge"
                );
                let mut edges = Vec::with_capacity(existing.len() + batch.len());
                let mut origins = Vec::with_capacity(edges.capacity());
                let mut batch = batch.into_iter().peekable();
                for (edge, origin) in existing.into_iter().zip(existing_origins) {
                    if edge.membership().is_some() {
                        let key = Self::member_key(&edge);
                        while let Some((new, new_origin)) =
                            batch.next_if(|(new, _)| Self::member_key(new) < key)
                        {
                            edges.push(new);
                            origins.push(new_origin);
                        }
                    }
                    edges.push(edge);
                    origins.push(origin);
                }
                for (new, new_origin) in batch {
                    edges.push(new);
                    origins.push(new_origin);
                }
                *inputs = edges;
                *row = origins;
            });
        }
    }

    /// Remove every member of `bundle` from its sink, in canonical order,
    /// each with its site and its origin: one pass per sink partitions its
    /// edges and origin row, keeping the order of both the kept and the
    /// taken.
    fn take_members(
        &mut self,
        bundle: BundleId,
        map: &mut OriginRows,
    ) -> Vec<(GraphEdge, Site, Origin)> {
        let wiring = self.bundles[bundle.index()].wiring;
        let sites: Vec<(usize, Site)> = self
            .output_sinks
            .wired()
            .filter_map(|(sink_idx, sink)| {
                let site = Site::of(sink.kind, &wiring);
                debug_assert!(
                    site.is_some() || !sink.inputs.iter().any(|edge| edge.is_member_of(bundle)),
                    "a member sits on a sink of its bundle's wiring"
                );
                site.map(|site| (sink_idx, site))
            })
            .collect();
        let mut taken = Vec::new();
        for (sink_idx, site) in sites {
            let row = &mut map.sinks[sink_idx];
            self.output_sinks.edit(sink_idx, |inputs| {
                let edges = std::mem::take(inputs);
                let origins = std::mem::take(row);
                debug_assert_eq!(edges.len(), origins.len(), "one origin per sink edge");
                let mut kept_origins = Vec::with_capacity(origins.len());
                for (edge, origin) in edges.into_iter().zip(origins) {
                    if edge.is_member_of(bundle) {
                        taken.push((edge, site, origin));
                    } else {
                        inputs.push(edge);
                        kept_origins.push(origin);
                    }
                }
                *row = kept_origins;
            });
        }
        taken
    }

    /// Remove `bundle`'s record and decrement every higher `BundleId`.
    fn drop_bundle_record(&mut self, bundle: BundleId, map: &mut OriginRows) {
        self.bundles.remove(bundle.index());
        map.bundles.remove(bundle.index());
        for sink in self.output_sinks.records_mut() {
            for edge in &mut sink.inputs.0 {
                if let EdgeRole::Member(Membership { bundle: id, .. }) = &mut edge.role {
                    debug_assert_ne!(*id, bundle, "the dropped bundle has no member");
                    if *id > bundle {
                        id.0 -= 1;
                    }
                }
            }
        }
    }

    /// The def-local bundle invariants (I2–I6, I10, `offset < 8`), checked
    /// in debug builds at every bundle-touching primitive's exit.
    fn debug_assert_bundles(&self) {
        if cfg!(debug_assertions) && !self.bundles.is_empty() {
            if let Err(violation) = self.check_local_invariants() {
                panic!("graph invariant violated: {violation:?}");
            }
        }
    }

    /// Every invariant that needs only the record and the edge (I2–I6, I10,
    /// `offset < 8`, capacity): members of one bundle keyed `(field, site)`
    /// unique, every member reading its bundle's source kind on a site its
    /// wiring maps that field to as far as the record decides
    /// ([`Wiring::admits_site`]: a `Ring` cell on its offset's direction, no
    /// `Ring` or `Plain` member on a drive), the I10 order. Source
    /// resolution and field-set membership need the input references
    /// ([`validate_graph`]).
    pub(crate) fn check_local_invariants(&self) -> Result<(), GraphInvariantViolation> {
        use GraphInvariantViolation as V;
        if self.bundles.len() > usize::from(u16::MAX) {
            return Err(V::TooManyBundles);
        }
        if self
            .compute_nodes
            .iter()
            .any(|node| node.inputs.iter().any(|e| e.membership().is_some()))
        {
            return Err(V::MemberOnComputeInput);
        }
        if self.bundles.iter().any(|bundle| {
            bundle
                .wiring
                .offset()
                .is_some_and(|offset| offset >= VOTE_DIRECTION_COUNT)
        }) {
            return Err(V::OffsetOutOfRange);
        }
        let slots_in_range = self.bundles.iter().all(|bundle| {
            LearningSlot::ALL
                .into_iter()
                .filter_map(|slot| bundle.slot(slot))
                .all(|learning| learning.in_range())
        });
        if !slots_in_range {
            return Err(V::PlasticityOutOfRange);
        }
        for occurrence in self.edge_sites() {
            let edge = self.edge_at(occurrence);
            let Some(learning) = edge.stored_learning() else {
                continue;
            };
            if !learning.in_range() {
                return Err(V::PlasticityOutOfRange);
            }
            if edge.membership().is_none() && !self.can_learn(occurrence) {
                return Err(V::IneligiblePlasticEdge);
            }
        }
        let mut members = vec![0u32; self.bundles.len()];
        let mut coordinates = HashSet::new();
        for (_, sink) in self.output_sinks.wired() {
            let mut previous: Option<(BundleId, u16)> = None;
            let mut in_members = false;
            for edge in sink.inputs.iter() {
                let Some(key) = Self::member_key(edge) else {
                    if in_members {
                        return Err(V::SinkOrder);
                    }
                    continue;
                };
                in_members = true;
                match previous.map(|previous| previous.cmp(&key)) {
                    Some(std::cmp::Ordering::Greater) => return Err(V::SinkOrder),
                    Some(std::cmp::Ordering::Equal) => return Err(V::DuplicateMember),
                    _ => {}
                }
                previous = Some(key);
                let (bundle, field) = key;
                let Some(record) = self.bundles.get(bundle.index()) else {
                    return Err(V::BundleIdOutOfRange);
                };
                let site = Site::of(sink.kind, &record.wiring).filter(|&site| {
                    member_field(edge.source).is_some()
                        && reads_source(edge.source, record)
                        && record.wiring.admits_site(field, site)
                });
                let Some(site) = site else {
                    return Err(V::MemberShape);
                };
                if !coordinates.insert((bundle, field, site)) {
                    return Err(V::DuplicateMember);
                }
                members[bundle.index()] += 1;
            }
        }
        if members.contains(&0) {
            return Err(V::EmptyBundle);
        }
        Ok(())
    }

    // ── Internal helpers ────────────────────────────────────────────────────

    /// Run `edit` on the edge at `occurrence`, an existing edge: a sink edge
    /// through the one sink edit, which never materializes a record here.
    fn edit_edge<R>(
        &mut self,
        occurrence: EdgeOccurrence,
        edit: impl FnOnce(&mut GraphEdge) -> R,
    ) -> R {
        let EdgeOccurrence { surface, index } = occurrence;
        match surface {
            EdgeSurface::ComputeInput(i) => edit(&mut self.compute_nodes.0[i].inputs.0[index]),
            EdgeSurface::SinkInput(i) => {
                self.output_sinks.edit(i, |inputs| edit(&mut inputs[index]))
            }
        }
    }

    /// Apply a remapping function to all `GraphSource::ComputeNode(idx)` edges
    /// across every edge container.
    fn remap_compute_sources(&mut self, remap: impl Fn(u16) -> u16) {
        self.for_each_edge_mut(|edge| {
            if let GraphSource::ComputeNode(idx) = &mut edge.source {
                *idx = remap(*idx);
            }
        });
    }

    /// Apply a closure to every `GraphEdge` across all containers.
    fn for_each_edge_mut(&mut self, mut f: impl FnMut(&mut GraphEdge)) {
        for node in &mut self.compute_nodes.0 {
            node.inputs.0.iter_mut().for_each(&mut f);
        }
        for sink in self.output_sinks.records_mut() {
            sink.inputs.0.iter_mut().for_each(&mut f);
        }
    }
}

#[cfg(test)]
impl CgpGraphBackendDef {
    /// Fill the bundle table to its `u16::MAX`-record limit with memberless
    /// records, so `add_bundle` and `add_sensor` refuse a further record on
    /// an otherwise full sink catalog (a preflight fixture; such a def fails
    /// `EmptyBundle`).
    pub(crate) fn exhaust_bundle_capacity(&mut self) {
        let record = Bundle::new(
            BundleSource::Memory { previous: false },
            Wiring::Plain {
                sink: crate::contracts::votes::VoteSink::Eat,
            },
        );
        self.bundles = vec![record; usize::from(u16::MAX)];
    }

    /// Drop the last bundle record (a capacity fixture, after
    /// [`Self::exhaust_bundle_capacity`]).
    pub(crate) fn drop_last_bundle_record(&mut self) {
        self.bundles.pop();
    }

    /// A silent `Ring` bundle on ring reference `ring_ref` into `kind` at
    /// `offset`, through [`Self::add_bundle`] (a fixture).
    pub(crate) fn add_ring_bundle(
        &mut self,
        ring_ref: u16,
        kind: crate::contracts::votes::DirectedVoteKind,
        offset: u8,
    ) -> BundleId {
        self.add_ring_bundle_mapped(ring_ref, kind, offset).0
    }

    /// [`Self::add_ring_bundle`] with the edit's inheritance mapping.
    pub(crate) fn add_ring_bundle_mapped(
        &mut self,
        ring_ref: u16,
        kind: crate::contracts::votes::DirectedVoteKind,
        offset: u8,
    ) -> (BundleId, GraphMapping) {
        let source = BundleSource::Sensor {
            ref_idx: ring_ref,
            field_set: 0,
        };
        let birth = BundleBirth {
            field_set: 0,
            wiring: Wiring::Ring { kind, offset },
            scale: 0.0,
        };
        self.add_bundle(source, FieldSet::Ring, birth)
            .expect("a ring fixture on a full catalog")
    }

    /// A silent `DirectionPair` bundle on pair `pair` (`layout`) of
    /// reference `ref_idx` into `kind` at `offset`, through
    /// [`Self::add_bundle`] (a fixture): the twelve compass members and one
    /// drive member per fact.
    pub(crate) fn add_pair_bundle(
        &mut self,
        ref_idx: u16,
        pair: u8,
        layout: crate::contracts::DirectionPair,
        kind: crate::contracts::votes::DirectedVoteKind,
        offset: u8,
    ) -> BundleId {
        self.add_pair_bundle_mapped(ref_idx, pair, layout, kind, offset)
            .0
    }

    /// [`Self::add_pair_bundle`] with the edit's inheritance mapping.
    pub(crate) fn add_pair_bundle_mapped(
        &mut self,
        ref_idx: u16,
        pair: u8,
        layout: crate::contracts::DirectionPair,
        kind: crate::contracts::votes::DirectedVoteKind,
        offset: u8,
    ) -> (BundleId, GraphMapping) {
        let source = BundleSource::Sensor {
            ref_idx,
            field_set: pair,
        };
        let birth = BundleBirth {
            field_set: pair,
            wiring: Wiring::DirectionPair { kind, offset },
            scale: 0.0,
        };
        self.add_bundle(source, FieldSet::Pair(layout), birth)
            .expect("a pair fixture on a full catalog")
    }
}

#[cfg(test)]
#[path = "container_tests.rs"]
mod tests;
