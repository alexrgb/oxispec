//! The areas of a project for the structure view: the folders that hold requirements, with how
//! much of each is implemented and verified and which files of code and tests say so.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

use anyhow::Result;
use oxispec_core::config;
use oxispec_core::graph::Graph;
use oxispec_core::id;
use oxispec_core::trace::{self, Kind};
use serde_json::{Value, json};

#[derive(Default)]
struct Area {
    requirements: usize,
    implemented: usize,
    scenarios: usize,
    verified: usize,
    code: BTreeSet<String>,
    tests: BTreeSet<String>,
}

fn slashed(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

// spec: REQ-SERVE-0007
/// The areas of the project, sorted by folder, or `None` when the project has no `tests` module
/// and nothing is known about its code. A scenario no test names, and a requirement no code
/// names, count as in `oxispec coverage`, whose numbers these are.
pub fn areas(root: &Path, graph: &Graph) -> Result<Option<Vec<Value>>> {
    let cfg = config::load(root)?;
    if !cfg.has("tests") {
        return Ok(None);
    }
    let annotations = trace::scan_tree_with(root, &cfg.trace)?.annotations;
    let coverage = trace::coverage(graph, &annotations, None);
    let unimplemented: HashSet<&str> = coverage.unimplemented.iter().map(String::as_str).collect();
    let unverified: HashSet<&str> = coverage.unverified.iter().map(String::as_str).collect();

    let mut by_folder: BTreeMap<String, Area> = BTreeMap::new();
    let mut folder_of: BTreeMap<&str, String> = BTreeMap::new();
    for node in graph.nodes.iter().filter(|n| n.ty == "requirement") {
        let folder = node.path.parent().map(slashed).unwrap_or_default();
        let area = by_folder.entry(folder.clone()).or_default();
        area.requirements += 1;
        if !unimplemented.contains(node.id.as_str()) {
            area.implemented += 1;
        }
        for scenario in node.requirements.iter().flat_map(|r| &r.scenarios) {
            let Some(anchor) = scenario
                .anchor
                .as_deref()
                .filter(|a| id::is_valid_segment(a))
            else {
                continue;
            };
            area.scenarios += 1;
            if !unverified.contains(format!("{}.{anchor}", node.id).as_str()) {
                area.verified += 1;
            }
        }
        folder_of.insert(node.id.as_str(), folder);
    }
    for a in trace::resolved(graph, &annotations) {
        let Some(folder) = folder_of.get(id::base_of(&a.target)) else {
            continue;
        };
        let area = by_folder.entry(folder.clone()).or_default();
        match a.kind {
            Kind::Implements => area.code.insert(slashed(&a.path)),
            Kind::Verifies => area.tests.insert(slashed(&a.path)),
        };
    }
    Ok(Some(
        by_folder
            .into_iter()
            .map(|(folder, area)| {
                let name = folder.rsplit('/').next().unwrap_or("").to_string();
                json!({
                    "area": name,
                    "folder": folder,
                    "requirements": area.requirements,
                    "implemented": area.implemented,
                    "scenarios": area.scenarios,
                    "verified": area.verified,
                    "code": area.code,
                    "tests": area.tests,
                })
            })
            .collect(),
    ))
}
