//! Runs of test cases by hand (ADR-0008): a file under `test-runs/` of type `test-run`, with a
//! table of the test cases it holds, the result of each, a note and the hash of what was tested.
//!
//! E043 a run has no `run_by`              E044 a run's status is not running or done
//! E045 a row names an ID that is not a test case
//! E046 a row has a result that is not passed, failed or blocked

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::finding::Finding;
use crate::graph::Graph;
use crate::node::Node;

/// The results a row of a run may have. An empty cell is a test case not run yet.
pub const RESULTS: &[&str] = &["passed", "failed", "blocked"];

/// The statuses of a run.
pub const STATUSES: &[&str] = &["running", "done"];

/// One row of the table of a run, as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunRow {
    pub test_case: String,
    pub result: String,
    pub note: String,
    pub hash: String,
    /// The line of the row in the file.
    pub line: usize,
}

/// The cells of a `| a | b |` line, with `\|` kept as a pipe.
fn cells(line: &str) -> Vec<String> {
    let inner = line.trim().trim_start_matches('|');
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    let mut out = vec![String::new()];
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                chars.next();
                if let Some(s) = out.last_mut() {
                    s.push('|');
                }
            }
            '|' => out.push(String::new()),
            _ => {
                if let Some(s) = out.last_mut() {
                    s.push(c);
                }
            }
        }
    }
    out.iter()
        .map(|c| c.replace(['`', '*'], "").trim().to_string())
        .collect()
}

/// A cell as it is written back: a pipe escaped, a line break as a space.
pub fn cell_text(text: &str) -> String {
    text.replace(['\n', '\r'], " ").replace('|', "\\|")
}

/// The rows of the first table of a run's body whose first column is `Test case`. `first_line`
/// is the line of the file the body starts at.
// spec: REQ-TESTRUN-0001
pub fn rows(body: &str, first_line: usize) -> Vec<RunRow> {
    let lines: Vec<&str> = body.lines().collect();
    let mut fence = false;
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].trim();
        if line.starts_with("```") || line.starts_with("~~~") {
            fence = !fence;
        }
        let header = (!fence && line.starts_with('|')).then(|| cells(line));
        let Some(header) = header.filter(|h| {
            h.first()
                .is_some_and(|c| c.eq_ignore_ascii_case("test case"))
        }) else {
            i += 1;
            continue;
        };
        let column = |name: &str| header.iter().position(|c| c.eq_ignore_ascii_case(name));
        let (result, note, hash) = (column("result"), column("note"), column("hash"));
        let mut out = Vec::new();
        // Skip the separator line.
        let mut j = i + 2;
        while j < lines.len() && lines[j].trim().starts_with('|') {
            let row = cells(lines[j]);
            let get = |at: Option<usize>| at.and_then(|a| row.get(a)).cloned().unwrap_or_default();
            if !row[0].is_empty() {
                out.push(RunRow {
                    test_case: row[0].clone(),
                    result: get(result),
                    note: get(note),
                    hash: get(hash),
                    line: first_line + j,
                });
            }
            j += 1;
        }
        return out;
    }
    Vec::new()
}

// spec: REQ-TESTRUN-0002
/// The hash of what a result was made against: the text of the test case and of each node it
/// verifies. A change to any of them makes a result old.
pub fn case_hash(graph: &Graph, case: &Node) -> String {
    let mut targets: Vec<String> = case
        .links
        .get("verifies")
        .into_iter()
        .flatten()
        .flat_map(|t| crate::refs::expand_range(t).unwrap_or_else(|| vec![t.clone()]))
        .map(|t| crate::id::base_of(&graph.canonical(&t)).to_string())
        .collect();
    targets.sort();
    targets.dedup();
    let mut hasher = blake3::Hasher::new();
    hasher.update(case.body_hash.as_bytes());
    for target in targets {
        hasher.update(b"\n");
        hasher.update(target.as_bytes());
        if let Some(node) = graph.get(&target) {
            hasher.update(node.body_hash.as_bytes());
        }
    }
    hasher.finalize().to_hex()[..12].to_string()
}

/// The result of a test case run by hand, from the latest run that holds a current one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ManualResult {
    pub result: String,
    pub run: String,
    pub date: Option<String>,
    pub note: String,
}

/// For each test case, its latest current result in a run, and the latest run whose result for it
/// is no longer current, when that run is later than the current one.
#[derive(Debug, Default)]
pub struct Manual {
    pub current: BTreeMap<String, ManualResult>,
    pub old: BTreeMap<String, ManualResult>,
}

/// The runs in order: by date, then by ID.
fn runs(graph: &Graph) -> Vec<&Node> {
    let mut runs: Vec<&Node> = graph.nodes.iter().filter(|n| n.ty == "test-run").collect();
    runs.sort_by(|a, b| (a.date.as_deref(), &a.id).cmp(&(b.date.as_deref(), &b.id)));
    runs
}

// spec: REQ-TESTRUN-0002
pub fn manual(graph: &Graph) -> Manual {
    let mut out = Manual::default();
    let mut hashes: BTreeMap<String, String> = BTreeMap::new();
    for run in runs(graph) {
        for row in &run.runs {
            if !RESULTS.contains(&row.result.as_str()) {
                continue;
            }
            let Some(case) = graph.get(&row.test_case).filter(|n| n.ty == "test-case") else {
                continue;
            };
            let hash = hashes
                .entry(case.id.clone())
                .or_insert_with(|| case_hash(graph, case));
            let result = ManualResult {
                result: row.result.clone(),
                run: run.id.clone(),
                date: run.date.clone(),
                note: row.note.clone(),
            };
            if !row.hash.is_empty() && row.hash == *hash {
                out.old.remove(&case.id);
                out.current.insert(case.id.clone(), result);
            } else {
                out.old.insert(case.id.clone(), result);
            }
        }
    }
    out
}

/// What a plan covers, each as the ID of its node.
fn covered(graph: &Graph, plan: &Node) -> BTreeSet<String> {
    plan.links
        .get("covers")
        .into_iter()
        .flatten()
        .flat_map(|t| crate::refs::expand_range(t).unwrap_or_else(|| vec![t.clone()]))
        .map(|t| crate::id::base_of(&graph.canonical(&t)).to_string())
        .collect()
}

/// What a test case verifies, each as the ID of its node.
fn verified_by(graph: &Graph, case: &Node) -> Vec<String> {
    case.links
        .get("verifies")
        .into_iter()
        .flatten()
        .map(|t| crate::id::base_of(&graph.canonical(t)).to_string())
        .collect()
}

/// The test cases of a plan: those that verify what it covers and those it covers by name,
/// leaving out retired ones.
// spec: REQ-TESTCASE-0004
pub fn plan_cases<'a>(graph: &'a Graph, plan: &Node) -> Vec<&'a Node> {
    let covered = covered(graph, plan);
    graph
        .nodes
        .iter()
        .filter(|n| n.ty == "test-case" && n.status.as_deref() != Some("retired"))
        .filter(|n| {
            covered.contains(&n.id) || verified_by(graph, n).iter().any(|t| covered.contains(t))
        })
        .collect()
}

/// The test cases of a plan by what they verify of what it covers, in the order it covers them.
/// A test case the plan covers by name is under its own ID.
// spec: REQ-TESTCASE-0004
pub fn plan_groups<'a>(graph: &'a Graph, plan: &Node) -> Vec<(String, Vec<&'a Node>)> {
    let cases = plan_cases(graph, plan);
    let order: Vec<String> = plan
        .links
        .get("covers")
        .into_iter()
        .flatten()
        .flat_map(|t| crate::refs::expand_range(t).unwrap_or_else(|| vec![t.clone()]))
        .map(|t| crate::id::base_of(&graph.canonical(&t)).to_string())
        .fold(Vec::new(), |mut v, t| {
            if !v.contains(&t) {
                v.push(t);
            }
            v
        });
    order
        .into_iter()
        .filter_map(|target| {
            let under: Vec<&Node> = cases
                .iter()
                .copied()
                .filter(|c| c.id == target || verified_by(graph, c).contains(&target))
                .collect();
            (!under.is_empty()).then_some((target, under))
        })
        .collect()
}

/// The runs that carry out a plan, in order.
pub fn plan_runs<'a>(graph: &'a Graph, plan: &Node) -> Vec<&'a Node> {
    runs(graph)
        .into_iter()
        .filter(|r| {
            r.links
                .get("runs")
                .into_iter()
                .flatten()
                .any(|t| graph.canonical(t) == plan.id)
        })
        .collect()
}

/// The test cases a run is for: with a plan, its test cases; without one, every test case. Those
/// marked `automated` are left out, as they run in code.
// spec: REQ-TESTRUN-0003
pub fn cases_to_run<'a>(graph: &'a Graph, plan: Option<&Node>) -> Vec<&'a Node> {
    let all: Vec<&Node> = match plan {
        Some(plan) => plan_cases(graph, plan),
        None => graph
            .nodes
            .iter()
            .filter(|n| n.ty == "test-case" && n.status.as_deref() != Some("retired"))
            .collect(),
    };
    all.into_iter()
        .filter(|n| n.fields.get("automation").map(String::as_str) != Some("automated"))
        .collect()
}

/// For the release gate `test-cases-run`: `None` when no plan is approved; else each test case
/// of an approved plan that is not `passed`, nor `blocked` with a note, with its state.
// spec: REQ-TESTCASE-0005
pub fn unfinished(
    graph: &Graph,
    status: &BTreeMap<String, crate::results::Status>,
    manual: &Manual,
) -> Option<Vec<(String, &'static str)>> {
    let plans: Vec<&Node> = graph
        .nodes
        .iter()
        .filter(|n| n.ty == "test-plan" && n.status.as_deref() == Some("approved"))
        .collect();
    if plans.is_empty() {
        return None;
    }
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for plan in plans {
        for case in plan_cases(graph, plan) {
            if !seen.insert(case.id.clone()) {
                continue;
            }
            let state = crate::results::test_case_state(status.get(&case.id).copied());
            let with_note = manual
                .current
                .get(&case.id)
                .is_some_and(|m| m.result == "blocked" && !m.note.trim().is_empty());
            let done = state == "passed" || (state == "blocked" && with_note);
            if !done {
                out.push((
                    case.id.clone(),
                    if state == "blocked" {
                        "blocked with no note"
                    } else {
                        state
                    },
                ));
            }
        }
    }
    Some(out)
}

// spec: REQ-TESTRUN-0001
pub fn check(graph: &Graph) -> Vec<Finding> {
    let mut out = Vec::new();
    for run in graph.nodes.iter().filter(|n| n.ty == "test-run") {
        let at = |f: Finding, line: usize| f.at(&run.path, Some(line)).node(&run.id);
        if run.fields.get("run_by").is_none_or(|v| v.trim().is_empty()) {
            out.push(at(
                Finding::error(
                    "E043",
                    format!("run {} has no `run_by`: who ran it", run.id),
                ),
                1,
            ));
        }
        match run.status.as_deref() {
            Some(s) if STATUSES.contains(&s) => {}
            other => out.push(at(
                Finding::error(
                    "E044",
                    format!(
                        "run {} has the status {:?}; it is one of {}",
                        run.id,
                        other.unwrap_or(""),
                        STATUSES.join(", ")
                    ),
                ),
                1,
            )),
        }
        for row in &run.runs {
            if !graph
                .get(&row.test_case)
                .is_some_and(|n| n.ty == "test-case")
            {
                out.push(at(
                    Finding::error(
                        "E045",
                        format!(
                            "run {} names {}, which is not a test case",
                            run.id, row.test_case
                        ),
                    ),
                    row.line,
                ));
            }
            if !row.result.is_empty() && !RESULTS.contains(&row.result.as_str()) {
                out.push(at(
                    Finding::error(
                        "E046",
                        format!(
                            "run {} gives {} the result {:?}; it is one of {}",
                            run.id,
                            row.test_case,
                            row.result,
                            RESULTS.join(", ")
                        ),
                    ),
                    row.line,
                ));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rows_of_the_run_table_are_read_with_their_lines() {
        let body = "# RUN-1: x\n\n| ID | Other |\n|---|---|\n| a | b |\n\n| Test case | Result | Note | Hash |\n|---|---|---|---|\n| TC-A-0001 | passed | | 3f2a |\n| **TC-A-0002** | failed | off by a \\| pipe | 9c41 |\n| TC-A-0003 | | | |\n";
        let rows = rows(body, 10);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].test_case, "TC-A-0001");
        assert_eq!(rows[0].line, 18);
        assert_eq!(rows[1].test_case, "TC-A-0002");
        assert_eq!(rows[1].note, "off by a | pipe");
        assert_eq!(rows[2].result, "");
    }
}
