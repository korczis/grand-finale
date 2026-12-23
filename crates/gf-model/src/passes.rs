//! What the routes from a check-in to a step pass, asked of two AlgoGlyph kernels.
//!
//! [`Routes::outcomes`] counts the routes by the outcomes they take (`path_labels`, package
//! `dag-path-labels`): the static safety invariant S1 reads it for every action. [`Routes::all_pass`]
//! says whether no route goes around a step (`dominators`, package `dominator-tree`): a window
//! needs the challenge it names on every route, and a quorum its attestation.
//!
//! What an outcome means for safety is decided in [`crate::validate`]; here the routes are only
//! counted. An edge with an end that is not in the plan leads nowhere.

use crate::plan::Plan;
use algoglyph_kernels::dominators::{dominator_tree, DominatorTree};
use algoglyph_kernels::path_labels::{path_labels, PathLabels};
use std::collections::BTreeMap;

/// The route took a window by its `elapsed` edge.
pub const ELAPSED: u8 = 1;
/// The route took a quorum by its `met` edge.
pub const MET: u8 = 2;
/// The route took an `unknown` edge.
pub const UNKNOWN: u8 = 4;
/// The route took a window by its `sos` edge.
pub const SOS: u8 = 8;

/// The flag of one edge, by the kind of the step it leaves and its outcome.
fn label(kind: &str, outcome: &str) -> u8 {
    match (kind, outcome) {
        ("window", "elapsed") => ELAPSED,
        ("quorum", "met") => MET,
        (_, "unknown") => UNKNOWN,
        ("window", "sos") => SOS,
        _ => 0,
    }
}

/// Every route of an acyclic plan from one step.
pub struct Routes<'p> {
    at: BTreeMap<&'p str, usize>,
    labels: PathLabels,
    tree: DominatorTree,
}

impl<'p> Routes<'p> {
    /// The routes from `start`; `None` when it is not a step of the plan.
    pub fn from(plan: &'p Plan, start: &str) -> Option<Self> {
        let mut at = BTreeMap::new();
        for (i, n) in plan.nodes.iter().enumerate() {
            at.entry(n.id.as_str()).or_insert(i);
        }
        let start = *at.get(start)?;
        let edges: Vec<(usize, usize, u8)> = plan
            .edges
            .iter()
            .filter_map(|e| {
                let (from, to) = (*at.get(e.from.as_str())?, *at.get(e.to.as_str())?);
                Some((from, to, label(plan.nodes[from].spec.kind(), &e.on)))
            })
            .collect();
        let plain: Vec<(usize, usize)> = edges.iter().map(|&(from, to, _)| (from, to)).collect();
        Some(Self {
            labels: path_labels(plan.nodes.len(), start, &edges).ok()?,
            tree: dominator_tree(plan.nodes.len(), start, &plain).ok()?,
            at,
        })
    }

    /// How many routes lead to `step` by the flags they collected, in increasing flags; empty when
    /// none does. A count stops at 2^53 - 1, the largest every reader of the report keeps exactly.
    pub fn outcomes(&self, step: &str) -> &[(u8, u64)] {
        self.at.get(step).map_or(&[], |&v| &self.labels.paths[v])
    }

    /// Whether some route leads to `step` and every one of them passes `through`.
    pub fn all_pass(&self, through: &str, step: &str) -> bool {
        match (self.at.get(through), self.at.get(step)) {
            (Some(&d), Some(&w)) => self.tree.dominates(d, w),
            _ => false,
        }
    }
}
