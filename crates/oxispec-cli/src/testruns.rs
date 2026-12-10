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

/// A value for the front matter, quoted unless it is plainly text. A short commit hash such as
/// `12e4567` is a number to YAML, and a name with `: ` or ` #` changes what the line means;
/// either one leaves the whole file unreadable or wrong.
fn yaml_text(value: &str) -> String {
    let plain = value.starts_with(char::is_alphabetic)
        && value
            .chars()
            .all(|c| c.is_alphanumeric() || " -_.".contains(c))
        && !value.ends_with(' ')
        && !["true", "false", "null", "yes", "no", "on", "off"]
            .contains(&value.to_ascii_lowercase().as_str());
    if plain {
        value.to_string()
    } else {
        // A JSON string is a double-quoted YAML string.
        serde_json::Value::from(value).to_string()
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
    let mut text = format!(
        "---\nid: {id}\ntype: test-run\nstatus: running\nrun_by: {}\ndate: {date}\n",
        yaml_text(&by)
    );
    if let Some(commit) = commit {
        text.push_str(&format!("commit: {}\n", yaml_text(&commit)));
    }
    if let Some(env) = start.environment {
        text.push_str(&format!("environment: {}\n", yaml_text(env)));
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

pub struct List<'a> {
    pub state: Option<&'a str>,
    pub automation: Option<&'a str>,
    pub plan: Option<&'a str>,
    pub json: bool,
}

// spec: REQ-TESTCASE-0006
/// The test cases with their state, automation and what they verify, filtered.
pub fn list(root: &Path, cfg: &config::Config, l: &List, cache: bool) -> Result<()> {
    const STATES: [&str; 4] = ["passed", "failed", "blocked", "not-run"];
    if let Some(s) = l.state
        && !STATES.contains(&s)
    {
        bail!("state `{s}` is not one of {}", STATES.join(", "));
    }
    if let Some(a) = l.automation
        && !oxispec_core::node::AUTOMATIONS.contains(&a)
    {
        bail!(
            "automation `{a}` is not one of {}",
            oxispec_core::node::AUTOMATIONS.join(", ")
        );
    }
    let graph = crate::load_graph(root, cache);
    let scan = oxispec_core::trace::scan_tree_with(root, &cfg.trace)?;
    let status = oxispec_core::results::scenario_status(
        &graph,
        &scan.annotations,
        &oxispec_core::results::load(root)?.unwrap_or_default(),
    );
    let cases: Vec<&oxispec_core::node::Node> = match l.plan {
        Some(id) => match graph.get(id) {
            Some(n) if n.ty == "test-plan" => testruns::plan_cases(&graph, n),
            Some(n) => bail!("{id} is a {}, not a test plan", n.ty),
            None => bail!("no test plan {id}"),
        },
        None => graph.nodes.iter().filter(|n| n.ty == "test-case").collect(),
    };
    let rows: Vec<(&oxispec_core::node::Node, &str, &str)> = cases
        .into_iter()
        .map(|n| {
            let state = oxispec_core::results::test_case_state(status.get(&n.id).copied());
            let automation = n.fields.get("automation").map_or("manual", String::as_str);
            (n, state, automation)
        })
        .filter(|(_, state, _)| l.state.is_none_or(|s| s.replace('-', " ") == *state))
        .filter(|(_, _, automation)| l.automation.is_none_or(|a| a == *automation))
        .collect();
    if l.json {
        let out = serde_json::json!({
            "schema_version": oxispec_core::OUTPUT_SCHEMA_VERSION,
            "test_cases": rows.iter().map(|(n, state, automation)| serde_json::json!({
                "id": n.id,
                "title": n.title,
                "status": n.status,
                "state": state,
                "automation": automation,
                "priority": n.fields.get("priority"),
                "verifies": n.links.get("verifies").cloned().unwrap_or_default(),
                "path": n.path,
            })).collect::<Vec<_>>(),
        });
        outln!("{}", serde_json::to_string_pretty(&out)?);
        return Ok(());
    }
    if rows.is_empty() {
        outln!("no test cases match");
        return Ok(());
    }
    for (n, state, automation) in &rows {
        let verifies = n
            .links
            .get("verifies")
            .map(|v| v.join(", "))
            .unwrap_or_default();
        outln!(
            "{:<16} {:<8} {:<10} {}{}",
            n.id,
            state,
            automation,
            n.title.as_deref().unwrap_or(""),
            if verifies.is_empty() {
                String::new()
            } else {
                format!("  → {verifies}")
            }
        );
    }
    outln!("{} test case(s)", rows.len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::yaml_text;

    #[test]
    fn a_value_that_yaml_would_read_as_something_else_is_quoted() {
        assert_eq!(yaml_text("Ana Lopez"), "Ana Lopez");
        assert_eq!(yaml_text("staging"), "staging");
        assert_eq!(yaml_text("abc1234"), "abc1234");
        for odd in [
            "12e4567", "1234567", "0123456", "true", "Ana: QA", "build #7",
        ] {
            assert_eq!(yaml_text(odd), format!("\"{odd}\""));
        }
    }
}
