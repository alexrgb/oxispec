//! `oxispec test-plan`: the plans, read against the tests and the risks.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::ExitCode;

use anyhow::{Result, bail};
use oxispec_core::testplan::{self, PlanReport};
use oxispec_core::testruns;
use oxispec_core::trace::{coverage, scan_tree_with};
use oxispec_core::{OUTPUT_SCHEMA_VERSION, config, index, results};
use serde_json::json;

/// The test cases of a plan with their states, by what they verify, and its runs.
// spec: REQ-TESTCASE-0004
struct Cases<'a> {
    groups: Vec<(String, Vec<(&'a oxispec_core::node::Node, &'static str)>)>,
    counts: BTreeMap<&'static str, usize>,
    runs: Vec<&'a oxispec_core::node::Node>,
}

const STATES: [&str; 4] = ["passed", "failed", "blocked", "not run"];

fn cases<'a>(
    graph: &'a oxispec_core::graph::Graph,
    plan: &oxispec_core::node::Node,
    status: &BTreeMap<String, results::Status>,
) -> Cases<'a> {
    let state = |id: &str| results::test_case_state(status.get(id).copied());
    let mut counts: BTreeMap<&'static str, usize> = STATES.iter().map(|s| (*s, 0)).collect();
    for case in testruns::plan_cases(graph, plan) {
        *counts.entry(state(&case.id)).or_default() += 1;
    }
    Cases {
        groups: testruns::plan_groups(graph, plan)
            .into_iter()
            .map(|(target, under)| {
                (
                    target,
                    under.into_iter().map(|c| (c, state(&c.id))).collect(),
                )
            })
            .collect(),
        counts,
        runs: testruns::plan_runs(graph, plan),
    }
}

fn cases_json(c: &Cases) -> serde_json::Value {
    json!({
        "by_target": c.groups.iter().map(|(target, under)| json!({
            "target": target,
            "test_cases": under.iter().map(|(n, s)| json!({
                "id": n.id, "title": n.title, "state": s,
                "automation": n.fields.get("automation"),
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "counts": c.counts,
        "runs": c.runs.iter().map(|r| json!({
            "id": r.id, "status": r.status, "date": r.date,
        })).collect::<Vec<_>>(),
    })
}

fn row_json(r: &PlanReport, c: &Cases) -> serde_json::Value {
    json!({
        "id": r.node.id,
        "title": r.node.title,
        "status": r.node.status,
        "requirements": r.requirements.iter().map(|q| json!({
            "id": q.id, "scenarios": q.scenarios,
            "unverified": q.unverified, "failing": q.failing,
        })).collect::<Vec<_>>(),
        "risks": r.risks.iter().map(|k| json!({
            "id": k.id, "level": k.level, "live": k.live,
            "mitigated_by": k.mitigations, "tested": k.tested,
        })).collect::<Vec<_>>(),
        "other": r.other,
        "test_cases": cases_json(c),
        "gaps": r.has_gaps(),
    })
}

pub fn run(
    root: &Path,
    id: Option<&str>,
    strict: bool,
    json_output: bool,
    cache: bool,
) -> Result<ExitCode> {
    let cfg = config::load(root)?;
    if !cfg.has("tests") {
        bail!("module `tests` is not enabled; run `oxispec modules add tests`");
    }
    let scan = scan_tree_with(root, &cfg.trace)?;
    let graph = index::load(root, cache).0;
    let cov = coverage(&graph, &scan.annotations, None);
    let unverified: BTreeSet<String> = cov.unverified.iter().cloned().collect();
    let imported = results::load(root)?;
    // States of test cases come from runs by hand too, so they are read with or without results.
    let status = results::scenario_status(
        &graph,
        &scan.annotations,
        imported.as_ref().unwrap_or(&results::Results::default()),
    );
    let failing: BTreeSet<String> = match &imported {
        Some(_) => status
            .iter()
            .filter(|(_, s)| **s == results::Status::Failing)
            .map(|(s, _)| s.clone())
            .collect(),
        None => BTreeSet::new(),
    };
    let mut reports = testplan::report(&graph, &unverified, &failing);
    if let Some(id) = id {
        match graph.get(id) {
            Some(n) if n.ty == "test-plan" => reports.retain(|r| r.node.id == n.id),
            Some(n) => bail!("{id} is a {}, not a test plan", n.ty),
            None => bail!("no node {id}"),
        }
    }
    let failed = strict
        && reports
            .iter()
            .any(|r| r.node.status.as_deref() == Some("approved") && r.has_gaps());
    if json_output {
        outln!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "schema_version": OUTPUT_SCHEMA_VERSION,
                "plans": reports
                    .iter()
                    .map(|r| row_json(r, &cases(&graph, r.node, &status)))
                    .collect::<Vec<_>>(),
            }))?
        );
        return Ok(if failed {
            ExitCode::FAILURE
        } else {
            ExitCode::SUCCESS
        });
    }
    if reports.is_empty() {
        outln!("no test plans; write one with `oxispec new test-plan \"Title\"`");
    }
    for r in &reports {
        let n = r.node;
        outln!(
            "{} {} ({})",
            n.id,
            n.title.as_deref().unwrap_or(""),
            n.status.as_deref().unwrap_or("no status")
        );
        for q in &r.requirements {
            let state = if q.unverified.is_empty() && q.failing.is_empty() {
                format!("{} scenario(s), all verified", q.scenarios)
            } else {
                format!(
                    "{} scenario(s); not verified: {}; failing: {}",
                    q.scenarios,
                    if q.unverified.is_empty() {
                        "none".into()
                    } else {
                        q.unverified.join(", ")
                    },
                    if q.failing.is_empty() {
                        "none".into()
                    } else {
                        q.failing.join(", ")
                    }
                )
            };
            outln!("    {}: {state}", q.id);
        }
        for k in &r.risks {
            let state = match (k.mitigations.is_empty(), k.tested) {
                (true, _) => "nothing mitigates it yet".to_string(),
                (false, true) => format!("mitigation tested ({})", k.mitigations.join(", ")),
                (false, false) => {
                    format!("mitigation not fully tested ({})", k.mitigations.join(", "))
                }
            };
            outln!(
                "    {} [{}{}]: {state}",
                k.id,
                k.level.unwrap_or("no level"),
                if k.live { ", live" } else { "" }
            );
        }
        let c = cases(&graph, n, &status);
        for o in &r.other {
            if c.groups.iter().any(|(t, _)| t == o) {
                continue;
            }
            outln!("    {o}: covered, but it is not a requirement or a risk, so it is not read");
        }
        if !c.groups.is_empty() {
            outln!(
                "  test cases: {}",
                STATES
                    .iter()
                    .map(|s| format!("{} {s}", c.counts[s]))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            for (target, under) in &c.groups {
                outln!("    {target}");
                for (case, state) in under {
                    outln!(
                        "      {}  {}  {state}{}",
                        case.id,
                        case.title.as_deref().unwrap_or(""),
                        match case.fields.get("automation").map(String::as_str) {
                            Some("automated") => "  (automated)",
                            _ => "",
                        }
                    );
                }
            }
        }
        if !c.runs.is_empty() {
            outln!("  runs:");
            for run in &c.runs {
                outln!(
                    "    {}  {}  {}",
                    run.id,
                    run.date.as_deref().unwrap_or(""),
                    run.status.as_deref().unwrap_or("no status")
                );
            }
        }
    }
    Ok(if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}
