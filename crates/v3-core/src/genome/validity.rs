//! The genome validity check (T30.F05, G12): the structural rule every
//! committed brain edit must leave the genome satisfying. Mutation's event
//! gate snapshots the draft, applies one event, runs this check and restores
//! the snapshot on any failure; the check itself reads only the genome.

use std::collections::HashSet;

use crate::contracts::NodeId;
use crate::genome::cgp::{validate_graph, GraphInvariantViolation};
use crate::genome::CreatureGenome;

/// Why a genome fails [`CreatureGenome::validate`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GenomeValidityError {
    /// The genome has no nodes, so nothing can execute.
    EmptyNodeList,
    /// The node at `node_index` repeats an earlier node's id.
    DuplicateNodeId { node_index: usize, node_id: NodeId },
    /// The Graph backend of the node at `node_index` breaks a graph invariant.
    Graph {
        node_index: usize,
        violation: GraphInvariantViolation,
    },
}

impl CreatureGenome {
    /// Check the genome's structure: a non-empty node list, then unique node
    /// ids, then [`validate_graph`] on every node in index order. Entry
    /// resolution, route-target resolution and behavioral viability are not
    /// checked; the runtime gives those soft defaults.
    ///
    /// # Errors
    ///
    /// The first failure in that order, with the failing node's index.
    pub fn validate(&self) -> Result<(), GenomeValidityError> {
        if self.nodes.is_empty() {
            return Err(GenomeValidityError::EmptyNodeList);
        }
        let mut seen: HashSet<NodeId> = HashSet::with_capacity(self.nodes.len());
        for (node_index, node) in self.nodes.iter().enumerate() {
            if !seen.insert(node.node_id) {
                return Err(GenomeValidityError::DuplicateNodeId {
                    node_index,
                    node_id: node.node_id,
                });
            }
        }
        for (node_index, node) in self.nodes.iter().enumerate() {
            validate_graph(node)
                .map_err(|violation| GenomeValidityError::Graph {
                    node_index,
                    violation,
                })?;
        }
        Ok(())
    }
}
