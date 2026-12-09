//! `oxispec trace` and `oxispec coverage`: how code and tests tie back to the specs.

use std::path::Path;
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use oxispec_core::results;
use oxispec_core::suspect::{self, ReviewState, State};
use oxispec_core::trace::{Annotation, Coverage, Kind, Scan, coverage, scan_tree_with};
use oxispec_core::{OUTPUT_SCHEMA_VERSION, config, id, index};
use serde_json::json;
use std::path::PathBuf;

use crate::git;

// spec: REQ-TRACE-0001
// spec: REQ-TRACE-0003
fn scan(root: &Path) -> Result<Scan> {
    let cfg = config::load(root)?;
    if !cfg.has("tests") {
        bail!("module `tests` is not enabled; run `oxispec modules add tests`");
    }
    let scan = scan_tree_with(root, &cfg.trace)?;
    Ok(scan)
}

/// The annotations for `suspect` and `confirm`. A project with entities and no `tests` module
/// has none, and the nodes that are about entities are still looked after.
fn annotations_for_links(root: &Path) -> Result<Vec<Annotation>> {
    let cfg = config::load(root)?;
    if cfg.has("tests") {
        Ok(scan_tree_with(root, &cfg.trace)?.annotations)
    } else if cfg.has("consistency") {
        Ok(Vec::new())
    } else {
        bail!("module `tests` is not enabled; run `oxispec modules add tests`");
    }
}

fn place(a: &Annotation) -> String {
    match &a.node {
        Some(id) => format!("{id} ({}:{})", a.path.display(), a.line),
        None => format!("{}:{}", a.path.display(), a.line),
    }
}

pub fn trace_command(
    root: &Path,
    target: Option<&str>,
    json_output: bool,
    cache: bool,
) -> Result<()> {
    let scan = scan(root)?;
    let graph = index::load(root, cache).0;
    let Some(target) = target else {
        if json_output {
            let out = json!({
                "schema_version": OUTPUT_SCHEMA_VERSION,
                "files_scanned": scan.files,
                "annotations": scan.annotations,
            });
            outln!("{}", serde_json::to_string_pretty(&out)?);
        } else {
            for a in &scan.annotations {
                let kind = match a.kind {
                    Kind::Implements => "spec",
                    Kind::Verifies => "verifies",
                };
                outln!("{:<34} {kind:<9} {}", place(a), a.target);
            }
            outln!(
                "{} annotations in {} files",
                scan.annotations.len(),
                scan.files
            );
        }
        return Ok(());
    };

    let Some(node) = graph.get(id::base_of(target)) else {
        // spec: REQ-IDS-0001
        // spec: REQ-IDS-0003
        if graph.refs().matches(target) && !graph.refs().needs_node(target) {
            return known_id(&scan, &graph, target, json_output);
        }
        bail!("no node with id {target}");
    };
    // spec: REQ-TRACE-0010
    // A node that `verifies` or `implements` this one counts like a test or a marker in code.
    let from_nodes = oxispec_core::trace::from_links(&graph, true);
    let mine: Vec<&Annotation> = scan
        .annotations
        .iter()
        .chain(from_nodes.iter())
        .filter(|a| id::base_of(&graph.canonical(&a.target)) == node.id)
        .collect();
    let implementers: Vec<&&Annotation> =
        mine.iter().filter(|a| a.kind == Kind::Implements).collect();
    // A node with no scenarios (a test case, say) is verified as a whole.
    let verifiers: Vec<&&Annotation> = if node.requirements.iter().any(|r| !r.scenarios.is_empty())
    {
        Vec::new()
    } else {
        mine.iter().filter(|a| a.kind == Kind::Verifies).collect()
    };
    let title = node
        .title
        .clone()
        .or_else(|| node.requirements.first().map(|r| r.name.clone()))
        .unwrap_or_default();
    // spec: REQ-TESTCASE-0003
    // The state of each test case, from the imported results; with none, every one is not run.
    let statuses = results::scenario_status(
        &graph,
        &scan.annotations,
        &results::load(root)?.unwrap_or_default(),
    );
    let state_of = |id: &str| results::test_case_state(statuses.get(id).copied());
    // spec: REQ-TESTRUN-0002
    let manual = oxispec_core::testruns::manual(&graph);
    let is_case = |id: &str| graph.get(id).is_some_and(|n| n.ty == "test-case");
    let state = (node.ty == "test-case").then(|| state_of(&node.id));
    // A test case among the verifiers is shown with its state.
    let place_with_state = |a: &Annotation| match a.node.as_deref().filter(|n| is_case(n)) {
        Some(case) => format!("{}  {}", place(a), state_of(case)),
        None => place(a),
    };

    // Per scenario: the tests that name it, or the requirement as a whole.
    let mut scenarios = Vec::new();
    for scenario in node.requirements.iter().flat_map(|r| &r.scenarios) {
        let anchor = scenario.anchor.clone();
        let tests: Vec<&&Annotation> = mine
            .iter()
            .filter(|a| a.kind == Kind::Verifies)
            .filter(|a| {
                let child = id::parse(&a.target).and_then(|p| p.child);
                child.is_none() || child == anchor.as_deref()
            })
            .collect();
        scenarios.push((anchor, scenario.name.clone(), tests));
    }

    if json_output {
        let out = json!({
            "schema_version": OUTPUT_SCHEMA_VERSION,
            "id": node.id,
            "title": title,
            "status": node.status,
            "state": state,
            "run": manual.current.get(&node.id),
            "old_run": manual.old.get(&node.id),
            "test_cases": verifiers
                .iter()
                .chain(scenarios.iter().flat_map(|(_, _, t)| t.iter()))
                .filter_map(|a| a.node.as_deref().filter(|n| is_case(n)))
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .map(|case| json!({"id": case, "state": state_of(case)}))
                .collect::<Vec<_>>(),
            "implemented_by": implementers,
            "verified_by": verifiers,
            "scenarios": scenarios.iter().map(|(anchor, name, tests)| json!({
                "anchor": anchor, "name": name, "verified_by": tests,
            })).collect::<Vec<_>>(),
        });
        outln!("{}", serde_json::to_string_pretty(&out)?);
        return Ok(());
    }
    outln!(
        "{}  {title}  ({})",
        node.id,
        node.status.as_deref().unwrap_or("no status")
    );
    if let Some(state) = state {
        match manual.current.get(&node.id) {
            Some(r) if state == r.result => {
                let note = if r.note.is_empty() {
                    String::new()
                } else {
                    format!(": {}", r.note)
                };
                outln!("state: {state} (run {}{note})", r.run);
            }
            _ => outln!("state: {state}"),
        }
        if let Some(old) = manual.old.get(&node.id) {
            outln!(
                "  the result in run {} is old: the test case or what it verifies changed since",
                old.run
            );
        }
    }
    outln!("implemented by:");
    if implementers.is_empty() {
        outln!("  nothing yet");
    }
    for a in implementers {
        outln!("  {}", place(a));
    }
    if !verifiers.is_empty() {
        outln!("verified by:");
        for a in verifiers {
            outln!("  {}", place_with_state(a));
        }
    }
    outln!("scenarios:");
    if scenarios.is_empty() {
        outln!("  none");
    }
    for (anchor, name, tests) in scenarios {
        let label = anchor.unwrap_or_else(|| "(no anchor)".to_string());
        if tests.is_empty() {
            outln!("  {label:<12} {name}: NOT VERIFIED");
        } else {
            let places: Vec<String> = tests.iter().map(|a| place_with_state(a)).collect();
            outln!("  {label:<12} {name}: verified by {}", places.join(", "));
        }
    }
    Ok(())
}

/// `trace` on an ID that a pattern of the project matches and no node has: where it is named.
fn known_id(
    scan: &Scan,
    graph: &oxispec_core::graph::Graph,
    target: &str,
    json_output: bool,
) -> Result<()> {
    let refs = graph.refs();
    let kind = refs.kind(target).unwrap_or_default();
    let url = refs.url(target);
    let mentions: Vec<&Annotation> = scan
        .annotations
        .iter()
        .filter(|a| a.target == target)
        .collect();
    if json_output {
        let out = json!({
            "schema_version": OUTPUT_SCHEMA_VERSION,
            "id": target,
            "node": false,
            "kind": kind,
            "external": refs.is_external(target),
            "url": url,
            "mentioned_by": mentions,
        });
        outln!("{}", serde_json::to_string_pretty(&out)?);
        return Ok(());
    }
    outln!("{target}  ({kind}, no node of its own)");
    if let Some(url) = url {
        outln!("link: {url}");
    }
    outln!("named by:");
    if mentions.is_empty() {
        outln!("  nothing yet");
    }
    for a in mentions {
        outln!("  {}", place(a));
    }
    Ok(())
}

pub struct CoverageOptions {
    pub status: Option<String>,
    pub fail_under: Option<f64>,
    /// Only scenarios whose tests passed count as covered.
    pub require_pass: bool,
    pub all: bool,
    pub json: bool,
    pub cache: bool,
}

fn list(title: &str, items: &[String], all: bool) {
    if items.is_empty() {
        return;
    }
    outln!("{title}:");
    let shown = if all {
        items.len()
    } else {
        items.len().min(20)
    };
    for item in &items[..shown] {
        outln!("  {item}");
    }
    if shown < items.len() {
        outln!(
            "  ... and {} more (--all shows everything)",
            items.len() - shown
        );
    }
}

// spec: REQ-TRACE-0002
pub fn coverage_command(root: &Path, options: &CoverageOptions) -> Result<ExitCode> {
    let scan = scan(root)?;
    let graph = index::load(root, options.cache).0;
    let result: Coverage = coverage(&graph, &scan.annotations, options.status.as_deref());
    if let Some(wanted) = options.status.as_deref() {
        let seen: std::collections::BTreeSet<&str> = graph
            .nodes
            .iter()
            .filter(|n| {
                n.ty == "requirement" || oxispec_core::trace::TESTED_TYPES.contains(&n.ty.as_str())
            })
            .filter_map(|n| n.status.as_deref())
            .collect();
        if !seen.iter().any(|s| s.eq_ignore_ascii_case(wanted)) {
            let list: Vec<&str> = seen.into_iter().collect();
            eprintln!(
                "warning: nothing that coverage counts has the status `{wanted}`; statuses in use: {}",
                if list.is_empty() {
                    "none".into()
                } else {
                    list.join(", ")
                }
            );
        }
    }

    // What the imported test results say, for the scenarios that are in scope.
    let imported = results::load(root)?;
    // spec: REQ-TESTRUN-0002
    // Results recorded in runs by hand count too, so a project with only those may ask for them.
    let has_runs = graph
        .nodes
        .iter()
        .any(|n| n.ty == "test-run" && !n.runs.is_empty());
    if options.require_pass && imported.is_none() && !has_runs {
        bail!("no test results were imported; run `oxispec results import FILE` first");
    }
    let in_scope: std::collections::BTreeSet<String> = graph
        .nodes
        .iter()
        .filter(|n| n.ty == "requirement")
        .filter(|n| {
            options
                .status
                .as_deref()
                .is_none_or(|s| oxispec_core::trace::status_matches(n.status.as_deref(), s))
        })
        .flat_map(|n| {
            n.requirements
                .iter()
                .flat_map(|r| &r.scenarios)
                .filter_map(|s| s.anchor.as_ref())
                .map(|a| format!("{}.{a}", n.id))
        })
        .collect();
    // The nodes with no scenarios that a test is written for, in scope the same way.
    let nodes_in_scope: std::collections::BTreeSet<String> = graph
        .nodes
        .iter()
        .filter(|n| oxispec_core::trace::TESTED_TYPES.contains(&n.ty.as_str()))
        .filter(|n| {
            options
                .status
                .as_deref()
                .is_none_or(|s| oxispec_core::trace::status_matches(n.status.as_deref(), s))
        })
        .map(|n| n.id.clone())
        .collect();
    let statuses = if imported.is_some() || has_runs {
        let none = results::Results::default();
        results::scenario_status(
            &graph,
            &scan.annotations,
            imported.as_ref().unwrap_or(&none),
        )
    } else {
        Default::default()
    };
    // spec: REQ-RESULTS-0001
    let with_status = |scope: &std::collections::BTreeSet<String>, wanted: results::Status| {
        statuses
            .iter()
            .filter(|(id, st)| **st == wanted && scope.contains(*id))
            .map(|(id, _)| id.clone())
            .collect::<Vec<String>>()
    };
    let by_status = |wanted: results::Status| -> Vec<String> {
        let mut found = with_status(&in_scope, wanted);
        found.extend(with_status(&nodes_in_scope, wanted));
        found
    };
    let passing = with_status(&in_scope, results::Status::Passing);
    let nodes_passing = with_status(&nodes_in_scope, results::Status::Passing);
    let failing = by_status(results::Status::Failing);
    let skipped = with_status(&in_scope, results::Status::Skipped);
    let nodes_skipped = with_status(&nodes_in_scope, results::Status::Skipped);
    let no_result = by_status(results::Status::NoResult);
    // Verified only by a link from another node: no result can belong to it.
    let nodes_without_test: Vec<String> = nodes_in_scope
        .iter()
        .filter(|id| !statuses.contains_key(*id) && !result.nodes_unverified.contains(id))
        .cloned()
        .collect();
    let nodes_passing_percent = if result.nodes == 0 {
        100.0
    } else {
        nodes_passing.len() as f64 * 100.0 / result.nodes as f64
    };
    let passing_percent = if result.scenarios == 0 {
        100.0
    } else {
        passing.len() as f64 * 100.0 / result.scenarios as f64
    };
    let head = git::resolve_rev(root, "HEAD").ok().map(|r| r.oid);
    let stale = imported
        .as_ref()
        .is_some_and(|found| found.commit.is_some() && found.commit != head);

    let scenario_percent = if options.require_pass {
        passing_percent
    } else {
        result.verified_percent()
    };
    let node_percent = if options.require_pass {
        nodes_passing_percent
    } else {
        result.nodes_percent()
    };
    let below = options.fail_under.is_some_and(|min| {
        result.implemented_percent() < min || scenario_percent < min || node_percent < min
    });
    let failed = below
        || result
            .findings
            .iter()
            .any(|f| f.severity == oxispec_core::finding::Severity::Error)
        || (options.require_pass && !failing.is_empty());

    if options.json {
        let out = json!({
            "schema_version": OUTPUT_SCHEMA_VERSION,
            "files_scanned": scan.files,
            "annotations": scan.annotations.len(),
            "requirements": result.requirements,
            "implemented": result.implemented,
            "implemented_percent": result.implemented_percent(),
            "unimplemented": result.unimplemented,
            "scenarios": result.scenarios,
            "verified": result.verified,
            "verified_percent": result.verified_percent(),
            "unverified": result.unverified,
            "unanchored_scenarios": result.unanchored_scenarios,
            "nodes": result.nodes,
            "nodes_verified": result.nodes_verified,
            "nodes_percent": result.nodes_percent(),
            "nodes_unverified": result.nodes_unverified,
            "findings": result.findings,
            "results": (imported.is_some() || has_runs).then(|| json!({
                "tests": imported.as_ref().map_or(0, |found| found.tests.len()),
                "commit": imported.as_ref().and_then(|found| found.commit.clone()),
                "stale": stale,
                "passing": passing.len(),
                "passing_percent": passing_percent,
                "nodes_passing": nodes_passing.len(),
                "nodes_passing_percent": nodes_passing_percent,
                "nodes_without_test": nodes_without_test,
                "failing": failing,
                "skipped": by_status(results::Status::Skipped),
                "no_result": no_result,
            })),
            "failed": failed,
        });
        outln!("{}", serde_json::to_string_pretty(&out)?);
    } else {
        for f in &result.findings {
            outln!("{}", crate::finding_line(f));
            if let Some(path) = &f.path {
                outln!("  --> {}:{}", path.display(), f.line.unwrap_or(1));
            }
        }
        list("not implemented", &result.unimplemented, options.all);
        list("not verified", &result.unverified, options.all);
        list(
            "nodes nothing verifies",
            &result.nodes_unverified,
            options.all,
        );
        // spec: REQ-TRACE-0010
        let share = |part: usize, whole: usize, percent: f64, word: &str| {
            if whole == 0 {
                "n/a".to_string()
            } else {
                format!("{part} {word} of {whole} ({percent:.0}%)")
            }
        };
        outln!(
            "requirements: {}",
            share(
                result.implemented,
                result.requirements,
                result.implemented_percent(),
                "implemented"
            )
        );
        outln!(
            "scenarios:    {}",
            share(
                result.verified,
                result.scenarios,
                result.verified_percent(),
                "verified"
            )
        );
        if result.nodes > 0 {
            outln!(
                "stories, use cases, rules, statements: {}",
                share(
                    result.nodes_verified,
                    result.nodes,
                    result.nodes_percent(),
                    "verified"
                )
            );
        }
        if imported.is_some() || has_runs {
            list("failing", &failing, options.all);
            list("no matching result", &no_result, options.all);
            if options.require_pass {
                list(
                    "nodes only another node verifies, with no test result",
                    &nodes_without_test,
                    options.all,
                );
            }
            let line = |part: usize, whole: usize, percent: f64, skipped: usize| {
                if whole == 0 {
                    return "n/a".to_string();
                }
                let skipped = if skipped == 0 {
                    String::new()
                } else {
                    format!(", {skipped} skipped")
                };
                format!("{part} of {whole} ({percent:.0}%){skipped}")
            };
            outln!(
                "passing:      {}",
                line(
                    passing.len(),
                    result.scenarios,
                    passing_percent,
                    skipped.len()
                )
            );
            if result.nodes > 0 {
                outln!(
                    "passing stories, use cases, rules, statements: {}",
                    line(
                        nodes_passing.len(),
                        result.nodes,
                        nodes_passing_percent,
                        nodes_skipped.len()
                    )
                );
            }
            if stale {
                outln!("note: the test results are from another commit than HEAD");
            }
        }
        if result.unanchored_scenarios > 0 {
            outln!(
                "{} scenarios have no {{#anchor}}, so no test can name them",
                result.unanchored_scenarios
            );
        }
        outln!(
            "{} annotations in {} files",
            scan.annotations.len(),
            scan.files
        );
        if below {
            outln!("below the --fail-under threshold");
        }
    }
    Ok(if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

fn place_of(link: &suspect::Link) -> String {
    match (&link.path, link.line) {
        (Some(path), Some(line)) => format!("{}:{line}", path.display()),
        _ => "(annotation gone)".to_string(),
    }
}

fn count(links: &[suspect::Link], state: State) -> usize {
    links.iter().filter(|l| l.state == state).count()
}

// spec: REQ-SUSPECT-0001
pub fn suspect_command(
    root: &Path,
    all: bool,
    strict: bool,
    json_output: bool,
    cache: bool,
) -> Result<ExitCode> {
    let annotations = annotations_for_links(root)?;
    let graph = index::load(root, cache).0;
    let lock = suspect::load(root)?;
    let links = suspect::links(&graph, &annotations, &lock);
    let reviews = suspect::reviews(&graph, &lock);
    let suspects = links.iter().filter(|l| l.state.is_suspect()).count();
    let unconfirmed = count(&links, State::Unconfirmed);
    let orphaned = count(&links, State::Orphaned);
    let ok = count(&links, State::Ok);
    let in_state = |s: ReviewState| reviews.iter().filter(|r| r.state == s).count();
    let (r_ok, r_suspect, r_unconfirmed, r_orphaned) = (
        in_state(ReviewState::Ok),
        in_state(ReviewState::Suspect),
        in_state(ReviewState::Unconfirmed),
        in_state(ReviewState::Orphaned),
    );
    let failed = suspects > 0
        || r_suspect > 0
        || (strict && unconfirmed + orphaned + r_unconfirmed + r_orphaned > 0);

    if json_output {
        let shown: Vec<&suspect::Link> = links
            .iter()
            .filter(|l| all || l.state != State::Ok)
            .collect();
        let out = json!({
            "schema_version": OUTPUT_SCHEMA_VERSION,
            "ok": ok,
            "suspect": suspects,
            "unconfirmed": unconfirmed,
            "orphaned": orphaned,
            "links": shown,
            "reviews": {
                "ok": r_ok,
                "suspect": r_suspect,
                "unconfirmed": r_unconfirmed,
                "orphaned": r_orphaned,
                "links": reviews
                    .iter()
                    .filter(|r| all || r.state != ReviewState::Ok)
                    .collect::<Vec<_>>(),
            },
            "failed": failed,
        });
        outln!("{}", serde_json::to_string_pretty(&out)?);
        return Ok(if failed {
            ExitCode::from(1)
        } else {
            ExitCode::SUCCESS
        });
    }
    for f in suspect::findings(&links) {
        outln!("{}", crate::finding_line(&f));
        if let Some(path) = &f.path {
            outln!("  --> {}:{}", path.display(), f.line.unwrap_or(1));
        }
    }
    for f in suspect::review_findings(&reviews) {
        outln!("{}", crate::finding_line(&f));
        if let Some(path) = &f.path {
            outln!("  --> {}", path.display());
        }
    }
    for r in &reviews {
        let label = match r.state {
            ReviewState::Unconfirmed => "unreviewed",
            ReviewState::Orphaned => "orphaned",
            ReviewState::Ok if all => "reviewed",
            _ => continue,
        };
        outln!("{label:<12} {} about {}", r.node, r.entity);
    }
    for link in &links {
        let label = match link.state {
            State::Unconfirmed => "unconfirmed",
            State::Orphaned => "orphaned",
            State::Ok if all => "ok",
            _ => continue,
        };
        outln!(
            "{label:<12} {} {} {}",
            link.target,
            place_of(link),
            link.symbol.as_deref().unwrap_or("")
        );
    }
    outln!(
        "{} links: {ok} ok, {suspects} suspect, {unconfirmed} unconfirmed, {orphaned} orphaned",
        links.len() - orphaned
    );
    if !reviews.is_empty() {
        outln!(
            "{} nodes about an entity: {r_ok} reviewed, {r_suspect} to review, {r_unconfirmed} unreviewed, {r_orphaned} orphaned",
            reviews.len() - r_orphaned
        );
    }
    if suspects + r_suspect > 0 {
        outln!("look at each one, then run `oxispec confirm ID` for those that are still right");
    } else if unconfirmed + orphaned + r_unconfirmed + r_orphaned > 0 {
        outln!("`oxispec confirm --all` records the links as they are now");
    }
    Ok(if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

pub fn confirm_command(
    root: &Path,
    ids: &[String],
    all: bool,
    dry_run: bool,
    cache: bool,
) -> Result<()> {
    if ids.is_empty() && !all {
        bail!("say which nodes to confirm, or use --all");
    }
    let annotations = annotations_for_links(root)?;
    let graph = index::load(root, cache).0;
    let mut lock = suspect::load(root)?;
    for given in ids {
        let base = id::base_of(given);
        if graph.get(base).is_none() {
            bail!("no node with id {given}");
        }
    }
    let bases: Vec<String> = ids.iter().map(|i| id::base_of(i).to_string()).collect();
    let filter = (!all).then_some(bases.as_slice());
    let done = suspect::confirm(&graph, &annotations, &mut lock, filter);
    let (reviewed, review_pruned) = suspect::confirm_reviews(&graph, &mut lock, filter);
    let (changed, dropped) = (done.confirmed + reviewed, done.pruned + review_pruned);
    if dry_run {
        outln!(
            "would confirm {changed} link(s) and drop {dropped} confirmation(s) whose link is gone"
        );
        return Ok(());
    }
    if changed + dropped > 0 {
        suspect::save(root, &lock)?;
    }
    outln!("confirmed {changed} link(s), dropped {dropped} confirmation(s) whose link is gone");
    if reviewed > 0 {
        outln!("{reviewed} of them are nodes that are about an entity");
    }
    if changed + dropped > 0 {
        outln!("commit {} to share it", suspect::LOCK_PATH);
    }
    Ok(())
}

/// `oxispec results import`: read test results from files and keep them.
// spec: REQ-RESULTS-0001
pub fn results_import(root: &Path, files: &[PathBuf], replace: bool) -> Result<()> {
    scan_module(root)?;
    let mut stored = if replace {
        results::Results::default()
    } else {
        results::load(root)?.unwrap_or_default()
    };
    let mut read = 0;
    for file in files {
        let text = std::fs::read_to_string(file)
            .with_context(|| format!("cannot read {}", file.display()))?;
        let found = results::parse(&file.display().to_string(), &text)?;
        read += found.len();
        stored.merge(found);
    }
    stored.commit = git::resolve_rev(root, "HEAD").ok().map(|r| r.oid);
    results::save(root, &stored)?;
    outln!(
        "imported {read} results from {} file(s); now {} tests: {} passed, {} failed, {} skipped",
        files.len(),
        stored.tests.len(),
        stored.count(results::Outcome::Pass),
        stored.count(results::Outcome::Fail),
        stored.count(results::Outcome::Skip)
    );
    Ok(())
}

pub fn results_show(root: &Path, json_output: bool) -> Result<()> {
    scan_module(root)?;
    let Some(stored) = results::load(root)? else {
        bail!("no test results were imported; run `oxispec results import FILE`");
    };
    if json_output {
        let out = json!({"schema_version": OUTPUT_SCHEMA_VERSION, "commit": stored.commit, "tests": stored.tests});
        outln!("{}", serde_json::to_string_pretty(&out)?);
        return Ok(());
    }
    for t in &stored.tests {
        let outcome = match t.outcome {
            results::Outcome::Pass => "pass",
            results::Outcome::Fail => "FAIL",
            results::Outcome::Skip => "skip",
        };
        outln!("{outcome:<5}{}", t.name);
    }
    outln!(
        "{} tests: {} passed, {} failed, {} skipped",
        stored.tests.len(),
        stored.count(results::Outcome::Pass),
        stored.count(results::Outcome::Fail),
        stored.count(results::Outcome::Skip)
    );
    Ok(())
}

pub fn results_clear(root: &Path) -> Result<()> {
    scan_module(root)?;
    results::clear(root)?;
    outln!("removed the imported test results");
    Ok(())
}

fn scan_module(root: &Path) -> Result<()> {
    let cfg = config::load(root)?;
    if !cfg.has("tests") {
        bail!("module `tests` is not enabled; run `oxispec modules add tests`");
    }
    Ok(())
}
