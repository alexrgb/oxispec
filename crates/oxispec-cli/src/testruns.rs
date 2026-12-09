//! `oxispec test-run`: runs of test cases by hand (ADR-0008). Only a person records a result:
//! the MCP server has no tool for it.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use oxispec_core::testruns::{self, RESULTS};
use oxispec_core::{config, edit};

use crate::git;

pub struct Start<'a> {
    pub plan: Option<&'a str>,
    pub title: Option<&'a str>,
    pub environment: Option<&'a str>,
    pub by: Option<&'a str>,
}

fn person(root: &Path, by: Option<&str>) -> Result<String> {
    match by {
        Some(by) => Ok(by.to_string()),
        None => git::user_name(root)?
            .context("say who runs the test cases with --by NAME, or set git user.name"),
    }
}

// spec: REQ-TESTRUN-0003
pub fn start(root: &Path, start: &Start, cache: bool) -> Result<(String, std::path::PathBuf)> {
    let graph = crate::load_graph(root, cache);
    let plan = match start.plan {
        Some(id) => match graph.get(id) {
            Some(n) if n.ty == "test-plan" => Some(n),
            Some(n) => bail!("{id} is a {}, not a test plan", n.ty),
            None => bail!("no test plan {id}"),
        },
        None => None,
    };
    let cases = testruns::cases_to_run(&graph, plan);
    if cases.is_empty() {
        bail!(match plan {
            Some(p) => format!(
                "{} has no test cases to run by hand: none verifies what it covers, or all are automated or retired",
                p.id
            ),
            None => "there are no test cases to run by hand: none, or all are automated or retired"
                .to_string(),
        });
    }
    let by = person(root, start.by)?;
    let date = oxispec_core::debt::today();
    let prefix = format!("RUN-{date}-");
    let next = graph
        .nodes
        .iter()
        .filter_map(|n| n.id.strip_prefix(&prefix)?.parse::<u32>().ok())
        .max()
        .unwrap_or(0)
        + 1;
    let id = format!("{prefix}{next:02}");
    let commit = git::resolve_rev(root, "HEAD")
        .ok()
        .map(|r| r.oid.chars().take(7).collect::<String>());
    let title = start.title.map_or_else(
        || match plan {
            Some(p) => format!("Run of {}", p.id),
            None => "Run of the test cases by hand".to_string(),
        },
        str::to_string,
    );
    let mut text =
        format!("---\nid: {id}\ntype: test-run\nstatus: running\nrun_by: {by}\ndate: {date}\n");
    if let Some(commit) = commit {
        text.push_str(&format!("commit: {commit}\n"));
    }
    if let Some(env) = start.environment {
        text.push_str(&format!("environment: {env}\n"));
    }
    if let Some(p) = plan {
        text.push_str(&format!("links:\n  runs: [{}]\n", p.id));
    }
    text.push_str(&format!(
        "---\n# {id}: {title}\n\n| Test case | Result | Note | Hash |\n|---|---|---|---|\n"
    ));
    for case in cases {
        text.push_str(&format!("| {} | | | |\n", case.id));
    }
    let rel = config::node_dir(root, "test-runs")?.join(format!("{}.md", id.to_ascii_lowercase()));
    crate::write_new(root, &rel, &text)?;
    Ok((id, rel))
}

pub struct Record<'a> {
    pub run: &'a str,
    pub test_case: &'a str,
    pub result: &'a str,
    pub note: Option<&'a str>,
}

// spec: REQ-TESTRUN-0002
/// Fills the row of a test case in a run: its result, a note and the hash of what was tested.
pub fn record(root: &Path, r: &Record, cache: bool) -> Result<String> {
    if !RESULTS.contains(&r.result) {
        bail!("result `{}` is not one of {}", r.result, RESULTS.join(", "));
    }
    if r.result == "blocked" && r.note.is_none_or(|n| n.trim().is_empty()) {
        bail!("a blocked test case needs --note saying why it could not be run");
    }
    let graph = crate::load_graph(root, cache);
    let run = match graph.get(r.run) {
        Some(n) if n.ty == "test-run" => n,
        Some(n) => bail!("{} is a {}, not a run", r.run, n.ty),
        None => bail!("no run {}", r.run),
    };
    if run.status.as_deref() == Some("done") {
        bail!("{} is done; a run is a record, so start a new one", run.id);
    }
    let case = match graph.get(r.test_case) {
        Some(n) if n.ty == "test-case" => n,
        Some(n) => bail!("{} is a {}, not a test case", r.test_case, n.ty),
        None => bail!("no test case {}", r.test_case),
    };
    let hash = testruns::case_hash(&graph, case);
    let note = testruns::cell_text(r.note.unwrap_or("").trim());
    let note = if note.is_empty() {
        " ".to_string()
    } else {
        format!(" {note} ")
    };
    let row = format!("| {} | {} |{note}| {hash} |", case.id, r.result);
    let path = root.join(&run.path);
    let text = fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    match run.runs.iter().find(|row| row.test_case == case.id) {
        Some(existing) => lines[existing.line - 1] = row,
        None => match run.runs.last() {
            Some(last) => lines.insert(last.line, row),
            None => {
                lines.push(String::new());
                lines.push("| Test case | Result | Note | Hash |".into());
                lines.push("|---|---|---|---|".into());
                lines.push(row);
            }
        },
    }
    let mut out = lines.join(newline);
    out.push_str(newline);
    fs::write(&path, out)?;
    Ok(format!("{}: {} {}", run.id, case.id, r.result))
}

/// Marks a run done. From then on it is a record.
pub fn done(root: &Path, id: &str, cache: bool) -> Result<String> {
    let graph = crate::load_graph(root, cache);
    let run = match graph.get(id) {
        Some(n) if n.ty == "test-run" => n,
        Some(n) => bail!("{id} is a {}, not a run", n.ty),
        None => bail!("no run {id}"),
    };
    let open = run.runs.iter().filter(|r| r.result.is_empty()).count();
    let path = root.join(&run.path);
    let text = fs::read_to_string(&path)?;
    let text =
        edit::set_fields(&text, &[("status", Some("done"))]).map_err(|e| anyhow::anyhow!("{e}"))?;
    fs::write(&path, text)?;
    Ok(if open == 0 {
        format!("{id} is done")
    } else {
        format!("{id} is done; {open} test case(s) in it have no result")
    })
}
