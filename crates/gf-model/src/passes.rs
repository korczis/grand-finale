//! What the routes from a check-in to a step pass, asked of two AlgoGlyph kernels.
//!
//! [`Routes::outcomes`] counts the routes by the outcomes they take (`path_labels`, package
//! `dag-path-labels`): the static safety invariant S1 reads it for every action. [`Routes::all_pass`]
//! says whether no route goes around a step (`dominators`, package `dominator-tree`): a window
//! needs the challenge it names on every route, and a quorum its attestation.
//!
//! What an outcome means for safety is decided in [`crate::validate`]; here the routes are only
//! counted. An edge with an end that is not in the plan leads nowhere.
//!
//! [`question`] writes the same routes down for another implementation (I0499).

use crate::plan::{Node, NodeSpec, Plan};
use crate::validate::path_refusal;
use algoglyph_kernels::dominators::{dominator_tree, DominatorTree};
use algoglyph_kernels::path_labels::{path_labels, PathLabels};
use serde::Serialize;
use std::collections::BTreeMap;

/// The route took a window by its `elapsed` edge.
pub const ELAPSED: u8 = 1;
/// The route took a quorum by its `met` edge.
pub const MET: u8 = 2;
/// The route took an `unknown` edge.
pub const UNKNOWN: u8 = 4;
/// The route took a window by its `sos` edge.
pub const SOS: u8 = 8;
/// The route took a window by its `duress` edge (semantics 2).
pub const DURESS: u8 = 16;
/// The route took a quorum by its `met` edge after a duress reply: every route to that quorum passes
/// one. The friends who met before it said nothing about the danger it tells of.
pub const MET_AFTER_DURESS: u8 = 32;

/// The flag of one edge, by the kind of the step it leaves and its outcome.
fn label(kind: &str, outcome: &str) -> u8 {
    match (kind, outcome) {
        ("window", "elapsed") => ELAPSED,
        ("quorum", "met") => MET,
        (_, "unknown") => UNKNOWN,
        ("window", "sos") => SOS,
        ("window", "duress") => DURESS,
        _ => 0,
    }
}

/// The routes invariant S1 is decided on, as a question any other implementation can answer: the
/// input AlgoGlyph's own tool `dag-path-labels` reads, and what its answer has to say.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RouteQuestion {
    /// The steps in the plan's order: a step's number is its place here.
    pub steps: Vec<String>,
    /// The number of the schedule, where every route starts.
    pub source: usize,
    /// Each edge as [from, to, flags].
    pub edges: Vec<(usize, usize, u8)>,
    pub effects: Vec<EffectRoutes>,
}

/// What may lead to one effect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EffectRoutes {
    pub action: String,
    /// The flags a route to it may have collected; a route with any other breaks S1 or S1a.
    pub may_pass: Vec<u8>,
}

/// Every flag a route of this plan can collect. Only a window that takes a duress reply has the last
/// two, so the question about any other plan stays as it was before there was one.
fn every_flag(plan: &Plan) -> u8 {
    let duress = |n: &Node| matches!(n.spec, NodeSpec::Window { duress: true, .. });
    let most = if plan.nodes.iter().any(duress) {
        DURESS | MET_AFTER_DURESS
    } else {
        0
    };
    ELAPSED | MET | UNKNOWN | SOS | most
}

/// The question for a plan whose every edge joins two of its steps; `None` for any other.
pub fn question(plan: &Plan) -> Option<RouteQuestion> {
    let at = numbers(plan);
    let source = *at.get(plan.schedule()?.id.as_str())?;
    let edges = labelled(plan, &at, source);
    if edges.len() != plan.edges.len() {
        return None;
    }
    let effects = plan.nodes.iter().filter_map(|n| match &n.spec {
        NodeSpec::Action { effect, .. } => Some(EffectRoutes {
            action: n.id.clone(),
            may_pass: (0..=every_flag(plan))
                .filter(|flags| path_refusal(effect, *flags).is_none())
                .collect(),
        }),
        _ => None,
    });
    Some(RouteQuestion {
        steps: plan.nodes.iter().map(|n| n.id.clone()).collect(),
        source,
        edges,
        effects: effects.collect(),
    })
}

/// Each step's number: its place in the plan.
fn numbers(plan: &Plan) -> BTreeMap<&str, usize> {
    let mut at = BTreeMap::new();
    for (i, n) in plan.nodes.iter().enumerate() {
        at.entry(n.id.as_str()).or_insert(i);
    }
    at
}

/// The plan's edges between its steps, each with its flags on the routes from `start`.
fn labelled(plan: &Plan, at: &BTreeMap<&str, usize>, start: usize) -> Vec<(usize, usize, u8)> {
    let mut edges: Vec<(usize, usize, u8)> = plan
        .edges
        .iter()
        .filter_map(|e| {
            let (from, to) = (*at.get(e.from.as_str())?, *at.get(e.to.as_str())?);
            Some((from, to, label(plan.nodes[from].spec.kind(), &e.on)))
        })
        .collect();
    if edges.iter().any(|e| e.2 == DURESS) {
        let found = path_labels(plan.nodes.len(), start, &edges)
            .expect("the start and every edge name a step");
        for e in edges.iter_mut().filter(|e| e.2 == MET) {
            if found.reaches(e.0) && found.every_path_has(e.0, DURESS) {
                e.2 |= MET_AFTER_DURESS;
            }
        }
    }
    edges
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
        let at = numbers(plan);
        let start = *at.get(start)?;
        let edges = labelled(plan, &at, start);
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
