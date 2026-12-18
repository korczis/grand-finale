//! The graph projection `grand-finale.graph/v1`: a plan as the nodes and labelled edges the
//! site's graph component draws, one file per plan and language under `site/static/gen/graph/`.
//! It is derived from the typed plan and gf-model's node-kind registry, never written by hand,
//! and carries no layout: the browser lays it out with ELK, and the plan's `ui` positions (which
//! the authorized digest excludes) are not read, so no visual field can reach authorization.

use gf_model::{Plan, NODE_KINDS};
use serde_json::{json, Value};

/// The contract name every projection file carries.
pub const SCHEMA: &str = "grand-finale.graph/v1";

/// One plan projected for one language. `kind_name` and `kind_text` give the localized name and
/// one-line description of a node kind; `source` is the plan file the projection was read from.
pub fn project(
    plan: &Plan,
    digest: &str,
    source: &str,
    kind_name: impl Fn(&str) -> String,
    kind_text: impl Fn(&str) -> String,
) -> Value {
    let nodes: Vec<Value> = plan
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let kind = n.spec.kind();
            let info = n.spec.info();
            // A terminal action's effect is simulated in this release; every other node is
            // evaluated by the engine itself.
            let status = if kind == "action" {
                "simulated"
            } else {
                "implemented"
            };
            let wired: Vec<&str> = plan
                .edges
                .iter()
                .filter(|e| e.from == n.id)
                .map(|e| e.on.as_str())
                .collect();
            let open: Vec<String> = n
                .spec
                .outcomes()
                .into_iter()
                .filter(|o| !wired.contains(&o.as_str()))
                .collect();
            json!({
                "id": n.id,
                "kind": kind,
                "kind_name": kind_name(kind),
                "kind_text": kind_text(kind),
                "label": n.label,
                "status": status,
                "terminal": info.terminal,
                "outcomes": n.spec.outcomes(),
                "unwired": open,
                "source": format!("{source}#/nodes/{i}"),
            })
        })
        .collect();
    let edges: Vec<Value> = plan
        .edges
        .iter()
        .map(|e| {
            let to_label = plan
                .node(&e.to)
                .map(|n| n.label.as_str())
                .unwrap_or_default();
            json!({"id": edge_id(&e.from, &e.on), "from": e.from, "to": e.to, "outcome": e.on,
                   "to_label": to_label})
        })
        .collect();
    json!({
        "schema": SCHEMA,
        "plan": plan.id,
        "revision": plan.revision,
        "title": plan.title,
        "plan_digest": digest,
        "source": source,
        "kinds": NODE_KINDS.iter().map(|k| k.kind).collect::<Vec<_>>(),
        "nodes": nodes,
        "edges": edges,
    })
}

/// An edge is named by where it starts and the outcome that takes it: the plan allows one edge
/// per (node, outcome), so this is unique and stable across revisions that keep the wiring.
pub fn edge_id(from: &str, outcome: &str) -> String {
    format!("{from}:{outcome}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reference() -> Plan {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let text =
            std::fs::read_to_string(root.join("fixtures/plans/journalist.plan.json")).unwrap();
        serde_json::from_str(&text).unwrap()
    }

    #[test]
    fn every_node_and_edge_is_projected_with_unique_ids_and_no_layout() {
        let plan = reference();
        let g = project(
            &plan,
            "d",
            "fixtures/plans/journalist.plan.json",
            |k| format!("N {k}"),
            |k| format!("T {k}"),
        );
        assert_eq!(g["schema"], SCHEMA);
        assert_eq!(g["nodes"].as_array().unwrap().len(), plan.nodes.len());
        assert_eq!(g["edges"].as_array().unwrap().len(), plan.edges.len());
        let mut ids: Vec<&str> = g["edges"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["id"].as_str().unwrap())
            .collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), plan.edges.len(), "edge ids are unique");
        let text = g.to_string();
        assert!(
            !text.contains("\"ui\""),
            "no layout field reaches the projection"
        );
        let action = g["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["kind"] == "action")
            .unwrap();
        assert_eq!(action["status"], "simulated");
        assert_eq!(action["kind_name"], "N action");
        assert!(action["source"].as_str().unwrap().contains("#/nodes/"));
    }
}
