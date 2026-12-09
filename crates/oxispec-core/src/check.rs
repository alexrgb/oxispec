//! Structural checks (layer 0): exact, fast, always on.
//!
//! E001 duplicate id       E002 dangling link        E003 missing id or type
//! E004 supersedes cycle   E005 invalid id format    E006 requirement without scenario
//! E007 requirement without SHALL or MUST            E008 requirement node without requirements
//! E009 link to a scenario that does not exist       E010 duplicate scenario anchor
//! E011 invalid scenario anchor
//! W027 task names an ID that does not exist  W028 merged change set with open tasks
//! W029 requirements of one domain are in more than one folder
//! E012 change set with a missing or unknown status
//! E013 approved or merged change set without `approved_by`
//! E042 alias that is invalid, is another node's ID, or belongs to two nodes
//! E028 to E031: format profiles, see `formats`
//! E017 to E019, W005, W006, I002: claims and the vocabulary, see `claims`
//! E020 to E024, W007, W008: state machines, see `machines`
//! E025 to E027, W009, W010: the architecture model, see `architecture`
//! W001 unknown node type  W004 unknown link kind    I001 external reference, not checked
//! W032, W033: status or field of a type declared under `types:`, see `formats`
//! W034 test case that verifies nothing  W037 test case with an unknown `automation`
//! W035, W036: a test case's `automation` against the tests in code, see `trace::automation`
//! E043 to E046: runs of test cases by hand, see `testruns`

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::change;
use crate::finding::{Finding, Severity};
use crate::graph::Graph;
use crate::id;
use crate::node::{KNOWN_LINK_KINDS, KNOWN_TYPES, Node};

pub fn check(graph: &Graph) -> Vec<Finding> {
    graph.checked.get_or_init(|| run_checks(graph)).clone()
}

/// Adds to W031 the type that the project's other IDs with the same first part have.
/// Nothing is guessed: without such nodes, or when they differ, the finding stays as it is.
// spec: REQ-FORMAT-0010
fn type_hints(graph: &Graph, findings: &mut [Finding]) {
    fn family(id: &str) -> Option<&str> {
        id.split_once('-').map(|(first, _)| first)
    }
    for finding in findings.iter_mut().filter(|f| f.code == "W031") {
        let Some(first) = finding.id.as_deref().and_then(family) else {
            continue;
        };
        let types: std::collections::BTreeSet<&str> = graph
            .nodes
            .iter()
            .filter(|n| family(&n.id) == Some(first))
            .map(|n| n.ty.as_str())
            .collect();
        if let (1, Some(ty)) = (types.len(), types.first()) {
            let hint = format!(" (other `{first}-` IDs here have `type: {ty}`)");
            finding.subject = Some(finding.message.clone());
            finding.message.push_str(&hint);
        }
    }
}

fn run_checks(graph: &Graph) -> Vec<Finding> {
    let mut findings = graph.findings.clone();
    type_hints(graph, &mut findings);
    duplicates(graph, &mut findings);
    aliases(graph, &mut findings);
    link_kinds(graph, &mut findings);
    // A user story has no SHALL; the other styles do.
    let normative = graph
        .formats
        .profile_for("requirement")
        .and_then(|p| p.style)
        .is_none_or(crate::styles::Style::needs_normative);
    for node in &graph.nodes {
        node_format(graph, node, &mut findings);
        links(graph, node, &mut findings);
        if node.ty == "requirement" {
            requirements(node, &mut findings, normative);
        }
        if node.ty == "test-case" {
            test_case(node, &mut findings);
        }
        if node.ty == "change" {
            change_set(node, &mut findings);
            tasks(graph, node, &mut findings);
        }
    }
    supersede_cycles(graph, &mut findings);
    domain_folders(graph, &mut findings);
    findings.extend(crate::formats::check(graph));
    findings.extend(crate::debt::check(graph));
    findings.extend(crate::risks::check(graph));
    findings.extend(crate::testplan::check(graph));
    findings.extend(crate::testruns::check(graph));
    findings.extend(crate::api::check(graph));
    findings.extend(crate::compliance::check(graph));
    findings.extend(crate::claims::check(graph));
    findings.extend(crate::entities::check(graph));
    findings.extend(crate::machines::check(graph));
    findings.extend(crate::architecture::check(graph));
    findings
        .sort_by(|a, b| (a.path.as_ref(), a.line, a.code).cmp(&(b.path.as_ref(), b.line, b.code)));
    findings
}

/// What a link target points at.
#[derive(Debug, PartialEq, Eq)]
pub enum LinkResolution {
    /// A node, or a scenario of a node, in this project.
    Ok,
    /// A namespaced ID that belongs to another project. Not checked here.
    External,
    /// An ID of a shape the project declares (`ids:`, `external:`) that no node has. Not checked.
    Reference,
    /// Not a valid ID.
    Invalid,
    /// The node does not exist.
    MissingNode,
    /// The node exists but has no scenario with this anchor.
    MissingScenario(String),
}

pub fn resolve_link(graph: &Graph, target: &str) -> LinkResolution {
    let Some(parsed) = id::parse(target) else {
        // spec: REQ-IDS-0004
        return if graph.get(target).is_some() && graph.refs().matches(target) {
            LinkResolution::Ok
        } else if graph.refs().needs_node(target) {
            LinkResolution::MissingNode
        } else if graph.refs().matches(target) {
            LinkResolution::Reference
        } else {
            LinkResolution::Invalid
        };
    };
    if let Some(namespace) = parsed.namespace {
        // A project of the same workspace was loaded: the link is checked there.
        return match (graph.external(namespace), target.split_once(':')) {
            (Some(other), Some((_, rest))) => resolve_link(other, rest),
            _ => LinkResolution::External,
        };
    }
    let Some(node) = graph.get(parsed.base) else {
        return if graph.refs().matches(target) && !graph.refs().needs_node(target) {
            LinkResolution::Reference
        } else {
            LinkResolution::MissingNode
        };
    };
    match parsed.child {
        Some(child) if !node.has_scenario(child) => {
            LinkResolution::MissingScenario(child.to_string())
        }
        _ => LinkResolution::Ok,
    }
}

// spec: REQ-FORMAT-0002
fn duplicates(graph: &Graph, out: &mut Vec<Finding>) {
    let mut seen: HashMap<&str, &Node> = HashMap::new();
    for n in &graph.nodes {
        if let Some(first) = seen.get(n.id.as_str()) {
            out.push(
                Finding::error(
                    "E001",
                    format!(
                        "duplicate id {} (first defined in {})",
                        n.id,
                        first.path.display()
                    ),
                )
                .at(&n.path, Some(1))
                .node(&n.id),
            );
        } else {
            seen.insert(&n.id, n);
        }
    }
}

// spec: REQ-FORMAT-0007
fn aliases(graph: &Graph, out: &mut Vec<Finding>) {
    let mut claimed: HashMap<&str, &Node> = HashMap::new();
    for n in &graph.nodes {
        for alias in &n.aliases {
            let own_shape = graph.refs().matches(alias);
            let message = match id::parse(alias) {
                Some(p) if p.namespace.is_none() && p.child.is_none() => {
                    if graph.nodes.iter().any(|o| o.id == *alias) {
                        format!("alias {alias} is the ID of another node")
                    } else if let Some(first) = claimed.get(alias.as_str()) {
                        if first.id == n.id {
                            continue;
                        }
                        format!("alias {alias} is also an alias of {}", first.id)
                    } else {
                        claimed.insert(alias, n);
                        continue;
                    }
                }
                _ if own_shape => {
                    if graph.nodes.iter().any(|o| o.id == *alias) {
                        format!("alias {alias} is the ID of another node")
                    } else if let Some(first) = claimed.get(alias.as_str()) {
                        if first.id == n.id {
                            continue;
                        }
                        format!("alias {alias} is also an alias of {}", first.id)
                    } else {
                        claimed.insert(alias, n);
                        continue;
                    }
                }
                _ => format!("invalid alias {alias:?}: use letters and digits between hyphens"),
            };
            out.push(
                Finding::error("E042", message)
                    .at(&n.path, Some(1))
                    .node(&n.id),
            );
        }
    }
}

fn node_format(graph: &Graph, node: &Node, out: &mut Vec<Finding>) {
    match id::parse(&node.id) {
        Some(p) if p.namespace.is_none() && p.child.is_none() => {}
        // spec: REQ-IDS-0004
        _ if graph.refs().matches(&node.id) => {}
        _ => out.push(
            Finding::error(
                "E005",
                format!(
                    "invalid id {:?}: use TYPE-NAME-0001 style, letters and digits between hyphens",
                    node.id
                ),
            )
            .at(&node.path, Some(1))
            .node(&node.id),
        ),
    }
    // spec: REQ-TYPES-0003
    if !KNOWN_TYPES.contains(&node.ty.as_str()) && !graph.formats.is_declared(&node.ty) {
        out.push(
            Finding::warning("W001", format!("unknown node type {:?}", node.ty))
                .at(&node.path, Some(1))
                .node(&node.id),
        );
    }
}

// spec: REQ-TESTCASE-0002
/// A test case that verifies nothing, or whose `automation` is not a known value. A retired test
/// case is left alone.
fn test_case(node: &Node, out: &mut Vec<Finding>) {
    if node.status.as_deref() == Some("retired") {
        return;
    }
    if node.links.get("verifies").is_none_or(Vec::is_empty) {
        out.push(
            Finding::warning(
                "W034",
                format!(
                    "test case {} verifies nothing; add a `verifies` link",
                    node.id
                ),
            )
            .at(&node.path, Some(node.origin.as_ref().map_or(1, |o| o.line)))
            .node(&node.id),
        );
    }
    if let Some(value) = node.fields.get("automation")
        && !crate::node::AUTOMATIONS.contains(&value.as_str())
    {
        out.push(
            Finding::warning(
                "W037",
                format!(
                    "test case {} has `automation: {value}`; it is one of {}",
                    node.id,
                    crate::node::AUTOMATIONS.join(", ")
                ),
            )
            .at(&node.path, Some(node.origin.as_ref().map_or(1, |o| o.line)))
            .node(&node.id),
        );
    }
}

// spec: REQ-TYPES-0002
/// An unknown link kind is one finding for the project, at the first node that uses it, with the
/// number of nodes and the first few of them, so a project that uses a kind of its own is told once.
fn link_kinds(graph: &Graph, out: &mut Vec<Finding>) {
    let mut seen: BTreeMap<&str, Vec<&Node>> = BTreeMap::new();
    for node in &graph.nodes {
        for kind in node.links.keys() {
            if !KNOWN_LINK_KINDS.contains(&kind.as_str()) {
                seen.entry(kind).or_default().push(node);
            }
        }
    }
    for (kind, nodes) in seen {
        let first = nodes[0];
        let names: Vec<&str> = nodes.iter().take(3).map(|n| n.id.as_str()).collect();
        let used = if nodes.len() == 1 {
            format!("used by {}", names[0])
        } else {
            format!(
                "used by {} nodes, among them {}",
                nodes.len(),
                names.join(", ")
            )
        };
        let mut finding = Finding::warning(
            "W004",
            format!(
                "unknown link kind `{kind}` ({used}; known: {})",
                KNOWN_LINK_KINDS.join(", ")
            ),
        )
        .at(&first.path, Some(1))
        .node(&first.id);
        finding.subject = Some(kind.to_string());
        finding.also = nodes[1..]
            .iter()
            .map(|n| (n.path.clone(), n.id.clone()))
            .collect();
        out.push(finding);
    }
}

// spec: REQ-FORMAT-0003
// spec: REQ-LINK-0003
fn links(graph: &Graph, node: &Node, out: &mut Vec<Finding>) {
    for (kind, targets) in &node.links {
        let targets = targets
            .iter()
            .flat_map(|t| crate::refs::expand_range(t).unwrap_or_else(|| vec![t.clone()]));
        for target in targets {
            let target = &target;
            let finding = match resolve_link(graph, target) {
                LinkResolution::Ok | LinkResolution::Reference => continue,
                LinkResolution::Invalid => {
                    Finding::error("E005", format!("invalid id {target:?} in `{kind}` link"))
                }
                LinkResolution::External => Finding::info(
                    "I001",
                    format!("external reference {target} in `{kind}` link is not checked"),
                ),
                LinkResolution::MissingNode => Finding::error(
                    "E002",
                    format!("dangling link: `{kind}` points to {target}, which does not exist"),
                ),
                LinkResolution::MissingScenario(anchor) => Finding::error(
                    "E009",
                    format!(
                        "dangling link: `{kind}` points to {target}, but {} has no scenario with anchor {{#{anchor}}}",
                        id::base_of(target)
                    ),
                ),
            };
            out.push(finding.at(&node.path, Some(1)).node(&node.id));
        }
    }
}

// spec: REQ-FORMAT-0004
fn requirements(node: &Node, out: &mut Vec<Finding>, normative: bool) {
    if node.requirements.is_empty() {
        out.push(
            Finding::error("E008", "requirement node has no `### Requirement:` block")
                .at(&node.path, Some(1))
                .node(&node.id),
        );
    }
    for r in &node.requirements {
        if r.scenarios.is_empty() {
            out.push(
                Finding::error(
                    "E006",
                    format!("requirement {:?} has no `#### Scenario:`", r.name),
                )
                .at(&node.path, Some(r.line))
                .node(&node.id),
            );
        }
        if normative && !r.has_normative {
            out.push(
                Finding::error(
                    "E007",
                    format!(
                        "requirement {:?} needs SHALL or MUST in its description",
                        r.name
                    ),
                )
                .at(&node.path, Some(r.line))
                .node(&node.id),
            );
        }
    }
    scenario_anchors(node, out);
}

// spec: REQ-CHANGE-0001, REQ-CHANGE-0002
// spec: REQ-CHANGE-0003
fn change_set(node: &Node, out: &mut Vec<Finding>) {
    let known = change::STATUSES.join(", ");
    match node.status.as_deref() {
        Some(status) if change::STATUSES.contains(&status) => {
            let approver = node.approved_by.as_deref().unwrap_or("").trim();
            if change::needs_approval(status) && approver.is_empty() {
                out.push(
                    Finding::error(
                        "E013",
                        format!("change set is {status} but has no `approved_by`"),
                    )
                    .at(&node.path, Some(1))
                    .node(&node.id),
                );
            }
        }
        Some(other) => out.push(
            Finding::error(
                "E012",
                format!("change set status {other:?} is not one of {known}"),
            )
            .at(&node.path, Some(1))
            .node(&node.id),
        ),
        None => out.push(
            Finding::error(
                "E012",
                format!("change set has no `status`; use one of {known}"),
            )
            .at(&node.path, Some(1))
            .node(&node.id),
        ),
    }
}

/// A task that names an ID which does not exist, and a merged change set with tasks still open.
/// A word such as `TC-POST-040` is only an ID that is missing when nodes of that kind exist: the
/// first part of the ID (`REQ`) is used by some node. A word that names a family of IDs rather than
/// one (`TC-CAL` where `TC-CAL-0001` exists, or one whose last part has no digit) is not an ID.
// spec: REQ-CHANGE-0005
fn tasks(graph: &Graph, node: &Node, out: &mut Vec<Finding>) {
    let kinds: std::collections::HashSet<&str> = graph
        .nodes
        .iter()
        .filter_map(|n| n.id.split('-').next())
        .collect();
    let family = |target: &str| {
        let last = target.rsplit('-').next().unwrap_or("");
        !last.chars().any(|c| c.is_ascii_digit())
            || graph.nodes.iter().any(|n| {
                n.id.strip_prefix(target)
                    .is_some_and(|r| r.starts_with('-'))
            })
    };
    for task in &node.tasks {
        for target in &task.refs {
            let kind = id::base_of(target).split('-').next().unwrap_or("");
            let why = match resolve_link(graph, target) {
                LinkResolution::MissingNode if kinds.contains(kind) && !family(target) => {
                    "does not exist".to_string()
                }
                LinkResolution::MissingScenario(anchor) => {
                    format!("has no scenario with anchor {{#{anchor}}}")
                }
                _ => continue,
            };
            out.push(
                Finding::warning("W027", format!("a task names {target}, which {why}"))
                    .at(&node.path, Some(task.line))
                    .node(&node.id),
            );
        }
    }
    let open = node.tasks.iter().filter(|t| !t.done).count();
    if node.status.as_deref() == Some("merged") && open > 0 {
        let first = node.tasks.iter().find(|t| !t.done).map(|t| t.line);
        out.push(
            Finding::warning(
                "W028",
                format!(
                    "change set is merged but {open} of {} tasks are still open",
                    node.tasks.len()
                ),
            )
            .at(&node.path, first)
            .node(&node.id),
        );
    }
}

/// Requirements whose IDs use one domain (`REQ-RISK-0001`) but sit in more than one folder under
/// `requirements/`: the folders are one functionality split in two, and `read` shows only one.
/// One finding for each folder after the first, at its first file.
// spec: REQ-FORMAT-0008
fn domain_folders(graph: &Graph, out: &mut Vec<Finding>) {
    use std::collections::BTreeMap;
    let mut by_domain: BTreeMap<String, BTreeMap<String, &Node>> = BTreeMap::new();
    for node in graph.nodes.iter().filter(|n| n.ty == "requirement") {
        let parts: Vec<&str> = node.id.split('-').collect();
        let Some(folder) = node
            .path
            .parent()
            .and_then(|d| d.file_name())
            .and_then(|n| n.to_str())
            .filter(|n| *n != "requirements")
        else {
            continue;
        };
        if parts.len() >= 3 {
            by_domain
                .entry(parts[1..parts.len() - 1].join("-"))
                .or_default()
                .entry(folder.to_string())
                .or_insert(node);
        }
    }
    for (domain, folders) in by_domain.iter().filter(|(_, f)| f.len() > 1) {
        let names: Vec<&str> = folders.keys().map(String::as_str).collect();
        for (folder, node) in folders.iter().skip(1) {
            out.push(
                Finding::warning(
                    "W029",
                    format!(
                        "the requirements of domain {domain} are in more than one folder ({}); {folder} is one of them",
                        names.join(", ")
                    ),
                )
                .at(&node.path, None)
                .node(&node.id),
            );
        }
    }
}

// spec: REQ-FORMAT-0005
fn scenario_anchors(node: &Node, out: &mut Vec<Finding>) {
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for scenario in node.requirements.iter().flat_map(|r| &r.scenarios) {
        let Some(anchor) = scenario.anchor.as_deref() else {
            continue;
        };
        if !id::is_valid_segment(anchor) {
            out.push(
                Finding::error(
                    "E011",
                    format!(
                        "invalid scenario anchor {{#{anchor}}}: use letters and digits only, for example {{#S1}}"
                    ),
                )
                .at(&node.path, Some(scenario.line))
                .node(&node.id),
            );
        } else if let Some(first) = seen.insert(anchor, scenario.line) {
            out.push(
                Finding::error(
                    "E010",
                    format!("scenario anchor {{#{anchor}}} is used twice (first on line {first})"),
                )
                .at(&node.path, Some(scenario.line))
                .node(&node.id),
            );
        }
    }
}

fn supersede_cycles(graph: &Graph, out: &mut Vec<Finding>) {
    fn visit<'a>(
        id: &'a str,
        index: &HashMap<&'a str, &'a Node>,
        done: &mut HashSet<&'a str>,
        stack: &mut Vec<&'a str>,
        cycles: &mut Vec<Vec<&'a str>>,
    ) {
        if done.contains(id) {
            return;
        }
        if let Some(pos) = stack.iter().position(|s| *s == id) {
            cycles.push(stack[pos..].to_vec());
            return;
        }
        stack.push(id);
        if let Some(node) = index.get(id) {
            for target in node.links.get("supersedes").into_iter().flatten() {
                visit(id::base_of(target), index, done, stack, cycles);
            }
        }
        stack.pop();
        done.insert(id);
    }

    let index: HashMap<&str, &Node> = graph.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let mut done = HashSet::new();
    let mut cycles = Vec::new();
    for n in &graph.nodes {
        visit(&n.id, &index, &mut done, &mut Vec::new(), &mut cycles);
    }
    for cycle in cycles {
        let first = cycle[0];
        let path = index.get(first).map(|n| n.path.clone());
        let mut f = Finding::new(
            "E004",
            Severity::Error,
            format!("supersedes cycle: {} -> {}", cycle.join(" -> "), first),
        )
        .node(first);
        if let Some(p) = path {
            f = f.at(&p, Some(1));
        }
        out.push(f);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse_file_text;
    use std::path::{Path, PathBuf};

    fn graph(files: &[(&str, &str)]) -> Graph {
        let mut nodes = Vec::new();
        for (name, text) in files {
            let (node, findings) = parse_file_text(Path::new(name), text);
            assert!(findings.is_empty(), "{findings:?}");
            nodes.extend(node);
        }
        Graph::from_nodes(nodes)
    }

    fn graph_with_findings(files: &[(&str, &str)]) -> Graph {
        let mut nodes = Vec::new();
        let mut all = Vec::new();
        for (name, text) in files {
            let (node, findings) = parse_file_text(Path::new(name), text);
            nodes.extend(node);
            all.extend(findings);
        }
        Graph::new(nodes, all)
    }

    fn codes(g: &Graph) -> Vec<&'static str> {
        check(g).iter().map(|f| f.code).collect()
    }

    const REQ: &str = "---\nid: REQ-A-0001\ntype: requirement\nlinks:\n  decided-by: ADR-0001\n---\n### Requirement: X\nIt SHALL work.\n\n#### Scenario: S\n- **WHEN** a\n- **THEN** b\n";
    const ADR: &str = "---\nid: ADR-0001\ntype: adr\n---\n# Decision\n";
    const REQ_ANCHORS: &str = "---\nid: REQ-A-0010\ntype: requirement\n---\n### Requirement: X\nIt SHALL work.\n\n#### Scenario: One {#S1}\n- **WHEN** a\n- **THEN** b\n\n#### Scenario: Two {#S2}\n- **WHEN** c\n- **THEN** d\n";

    fn adr_with_link(kind: &str, target: &str) -> String {
        format!("---\nid: ADR-0002\ntype: adr\nlinks:\n  {kind}: {target}\n---\n")
    }

    #[test]
    fn clean_graph_has_no_findings() {
        let g = graph(&[("r.md", REQ), ("a.md", ADR)]);
        assert!(codes(&g).is_empty());
    }

    // verifies: REQ-FORMAT-0003.S1
    #[test]
    fn dangling_link() {
        let g = graph(&[("r.md", REQ)]);
        assert_eq!(codes(&g), vec!["E002"]);
    }

    // verifies: REQ-FORMAT-0003.S3
    #[test]
    fn external_reference_is_info_only() {
        let text = REQ.replace("ADR-0001", "platform/identity:ADR-0009");
        let g = graph(&[("r.md", &text)]);
        assert_eq!(codes(&g), vec!["I001"]);
    }

    // verifies: REQ-FORMAT-0007.S2
    #[test]
    fn an_alias_that_is_taken_is_reported() {
        let node = |id: &str, aliases: &str| {
            format!(
                "---\nid: {id}\ntype: requirement\naliases: {aliases}\n---\n### Requirement: R\nThe system SHALL x.\n\n#### Scenario: S {{#S1}}\n- **WHEN** a\n- **THEN** b\n"
            )
        };
        let graph = Graph::from_sources([
            (PathBuf::from("a.md"), node("REQ-A-1", "[A-1]").into_bytes()),
            (
                PathBuf::from("b.md"),
                node("REQ-B-1", "[A-1, REQ-A-1]").into_bytes(),
            ),
            (
                PathBuf::from("c.md"),
                node("REQ-C-1", "[\"bad id\"]").into_bytes(),
            ),
        ]);
        let found = check(&graph);
        let e042: Vec<_> = found.iter().filter(|f| f.code == "E042").collect();
        assert_eq!(e042.len(), 3, "{e042:?}");
        assert!(found.iter().all(|f| f.code != "E001"));
    }

    // verifies: REQ-FORMAT-0007.S1
    #[test]
    fn a_link_to_an_alias_is_a_link_to_the_node() {
        let a = "---\nid: REQ-CAR-1\ntype: requirement\naliases: [CAR-1]\n---\n### Requirement: R\nThe system SHALL x.\n\n#### Scenario: S {#S1}\n- **WHEN** a\n- **THEN** b\n";
        let b =
            "---\nid: ADR-0001\ntype: adr\nlinks:\n  decided-by: [CAR-1.S1]\n---\n# ADR-0001: T\n";
        let graph = Graph::from_sources([
            (PathBuf::from("a.md"), a.as_bytes().to_vec()),
            (PathBuf::from("b.md"), b.as_bytes().to_vec()),
        ]);
        assert!(
            check(&graph)
                .iter()
                .all(|f| f.code != "E002" && f.code != "E009"),
            "{:?}",
            check(&graph)
        );
        assert_eq!(
            graph.get("CAR-1.S1").map(|n| n.id.as_str()),
            Some("REQ-CAR-1")
        );
        assert_eq!(graph.canonical("CAR-1.S1"), "REQ-CAR-1.S1");
        assert_eq!(graph.canonical("REQ-CAR-1"), "REQ-CAR-1");
        assert_eq!(graph.incoming("CAR-1").len(), 1);
        assert_eq!(graph.incoming("REQ-CAR-1").len(), 1);
    }

    // verifies: REQ-FORMAT-0002.S1
    #[test]
    fn duplicate_ids() {
        let g = graph(&[("a.md", ADR), ("b.md", ADR)]);
        assert_eq!(codes(&g), vec!["E001"]);
    }

    // verifies: REQ-FORMAT-0004.S1, REQ-FORMAT-0004.S2
    #[test]
    fn requirement_rules() {
        let text = "---\nid: REQ-A-0002\ntype: requirement\n---\n### Requirement: X\nIt works.\n";
        let g = graph(&[("r.md", text)]);
        let mut c = codes(&g);
        c.sort();
        assert_eq!(c, vec!["E006", "E007"]);
        let empty = "---\nid: REQ-A-0003\ntype: requirement\n---\nNothing here.\n";
        assert_eq!(codes(&graph(&[("r.md", empty)])), vec!["E008"]);
    }

    #[test]
    fn supersede_cycle() {
        let a = "---\nid: ADR-0001\ntype: adr\nlinks:\n  supersedes: ADR-0002\n---\n";
        let b = "---\nid: ADR-0002\ntype: adr\nlinks:\n  supersedes: ADR-0001\n---\n";
        let g = graph(&[("a.md", a), ("b.md", b)]);
        assert_eq!(codes(&g), vec!["E004"]);
    }

    #[test]
    fn unknown_type_warns_and_bad_id_errors() {
        let t = "---\nid: BAD\ntype: gizmo\n---\n";
        let mut c = codes(&graph(&[("t.md", t)]));
        c.sort();
        assert_eq!(c, vec!["E005", "W001"]);
    }

    // verifies: REQ-FORMAT-0006.S1
    #[test]
    fn incoming_links_are_computed() {
        let g = graph(&[("r.md", REQ), ("a.md", ADR)]);
        let incoming = g.incoming("ADR-0001");
        assert_eq!(incoming.len(), 1);
        assert_eq!(incoming[0].0.id, "REQ-A-0001");
        assert_eq!(incoming[0].1, "decided-by");
    }

    #[test]
    fn link_to_an_existing_scenario_is_clean() {
        let adr = adr_with_link("refines", "REQ-A-0010.S2");
        let g = graph(&[("r.md", REQ_ANCHORS), ("a.md", &adr)]);
        assert!(codes(&g).is_empty());
    }

    // verifies: REQ-FORMAT-0003.S2
    #[test]
    fn link_to_a_missing_scenario_is_reported() {
        let adr = adr_with_link("refines", "REQ-A-0010.S9");
        let g = graph(&[("r.md", REQ_ANCHORS), ("a.md", &adr)]);
        assert_eq!(codes(&g), vec!["E009"]);
        let message = &check(&g)[0].message;
        assert!(message.contains("{#S9}"), "{message}");
    }

    #[test]
    fn scenario_link_to_a_node_without_scenarios_is_reported() {
        let target = "---\nid: ADR-0001\ntype: adr\n---\n";
        let source = adr_with_link("refines", "ADR-0001.S1");
        let g = graph(&[("a.md", target), ("b.md", &source)]);
        assert_eq!(codes(&g), vec!["E009"]);
    }

    // verifies: REQ-FORMAT-0005.S1, REQ-FORMAT-0005.S2
    #[test]
    fn duplicate_and_invalid_anchors() {
        let dup = REQ_ANCHORS.replace("{#S2}", "{#S1}");
        assert_eq!(codes(&graph(&[("r.md", &dup)])), vec!["E010"]);
        let bad = REQ_ANCHORS.replace("{#S2}", "{#bad-id}");
        assert_eq!(codes(&graph(&[("r.md", &bad)])), vec!["E011"]);
    }

    // verifies: REQ-IDS-0004.S1
    // verifies: REQ-IDS-0004.S2
    #[test]
    fn an_id_of_the_projects_own_shape_may_have_one_segment() {
        let threat = "---\nid: T06\ntype: threat\naliases: [LLM08]\n---\n# Threat\n";
        let test = "---\nid: TC-A-0001\ntype: test-case\nlinks:\n  verifies: T06\n---\n";
        let files = [("t.md", threat), ("c.md", test)];
        let plain = graph(&files);
        assert!(codes(&plain).contains(&"E005"), "{:?}", check(&plain));
        let shaped = with_refs(
            graph(&files),
            &[("THREAT", "T[0-9]+"), ("LLM", "LLM[0-9]+")],
        );
        assert!(codes(&shaped).is_empty(), "{:?}", check(&shaped));
        assert_eq!(shaped.canonical("LLM08"), "T06");
        assert_eq!(
            resolve_link(&shaped, "T06"),
            LinkResolution::Ok,
            "a link to a node of that shape is a link to a node"
        );
    }

    // verifies: REQ-IDS-0005.S1
    // verifies: REQ-IDS-0005.S2
    #[test]
    fn a_shape_that_needs_a_node_has_dangling_links() {
        let threat = "---\nid: T06\ntype: threat\n---\n# Threat\n";
        let test = "---\nid: TC-A-0001\ntype: test-case\nlinks:\n  verifies: [T06, T99]\n---\n";
        let ids = std::collections::BTreeMap::from([(
            "THREAT".to_string(),
            crate::refs::IdPattern::Detailed {
                pattern: "T[0-9]{2}".into(),
                node: true,
            },
        )]);
        let g = graph(&[("t.md", threat), ("c.md", test)])
            .with_refs(crate::refs::Refs::new(&ids, &Default::default()).unwrap());
        let found: Vec<_> = check(&g).into_iter().collect();
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].code, "E002");
        assert!(found[0].message.contains("T99"), "{}", found[0].message);
        // The plain form of the same pattern leaves T99 a known reference.
        let plain = with_refs(
            graph(&[("t.md", threat), ("c.md", test)]),
            &[("THREAT", "T[0-9]{2}")],
        );
        assert!(check(&plain).is_empty(), "{:?}", check(&plain));
    }

    // verifies: REQ-TYPES-0001.S1
    #[test]
    fn the_kinds_of_document_a_product_team_writes_are_known_types() {
        for ty in [
            "user-story",
            "use-case",
            "business-rule",
            "open-question",
            "threat",
            "epic",
            "statement",
        ] {
            let text = format!("---\nid: DOC-A-0001\ntype: {ty}\n---\n# Thing\n");
            assert!(codes(&graph(&[("d.md", &text)])).is_empty(), "{ty}");
        }
    }

    // verifies: REQ-TYPES-0002.S1
    #[test]
    fn relates_to_is_a_known_link_kind() {
        let adr = adr_with_link("relates-to", "REQ-A-0010");
        let g = graph(&[("r.md", REQ_ANCHORS), ("a.md", &adr)]);
        assert!(codes(&g).is_empty(), "{:?}", check(&g));
    }

    // verifies: REQ-TYPES-0002.S2
    #[test]
    fn an_unknown_link_kind_used_by_many_nodes_is_one_finding() {
        let a = adr_with_link("frobnicates", "REQ-A-0010");
        let b = a.replace("ADR-0002", "ADR-0003");
        let c = a.replace("ADR-0002", "ADR-0004");
        let g = graph(&[
            ("r.md", REQ_ANCHORS),
            ("a.md", &a),
            ("b.md", &b),
            ("c.md", &c),
        ]);
        let found: Vec<_> = check(&g).into_iter().filter(|f| f.code == "W004").collect();
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].message.contains("3 nodes"), "{}", found[0].message);
    }

    #[test]
    fn unknown_link_kind_warns_once_per_kind() {
        let adr = adr_with_link("frobnicates", "REQ-A-0010");
        let g = graph(&[("r.md", REQ_ANCHORS), ("a.md", &adr)]);
        assert_eq!(codes(&g), vec!["W004"]);
    }

    fn with_refs(g: Graph, ids: &[(&str, &str)]) -> Graph {
        let ids = ids
            .iter()
            .map(|(k, v)| (k.to_string(), (*v).into()))
            .collect();
        g.with_refs(crate::refs::Refs::new(&ids, &Default::default()).unwrap())
    }

    // verifies: REQ-IDS-0001.S2
    #[test]
    fn a_link_to_a_known_id_without_a_node_is_not_dangling() {
        let text = adr_with_link("verifies", "TC-CAT-1200");
        let g = graph(&[("a.md", &text)]);
        assert_eq!(codes(&g), vec!["E002"]);
        let g = with_refs(graph(&[("a.md", &text)]), &[("TC", "TC-[A-Z]+-[0-9]+")]);
        assert!(codes(&g).is_empty(), "{:?}", check(&g));
    }

    // verifies: REQ-IDS-0002.S4
    #[test]
    fn a_range_in_a_link_is_checked_id_by_id() {
        let text = adr_with_link("verifies", "TC-CAT-1200..1202");
        let g = graph(&[("a.md", &text)]);
        assert_eq!(codes(&g), vec!["E002", "E002", "E002"]);
        let g = with_refs(graph(&[("a.md", &text)]), &[("TC", "TC-[A-Z]+-[0-9]+")]);
        assert!(codes(&g).is_empty(), "{:?}", check(&g));
    }

    #[test]
    fn resolve_link_covers_every_case() {
        let g = graph(&[("r.md", REQ_ANCHORS)]);
        assert_eq!(resolve_link(&g, "REQ-A-0010"), LinkResolution::Ok);
        assert_eq!(resolve_link(&g, "REQ-A-0010.S1"), LinkResolution::Ok);
        assert_eq!(
            resolve_link(&g, "REQ-A-0010.S7"),
            LinkResolution::MissingScenario("S7".into())
        );
        assert_eq!(resolve_link(&g, "REQ-X-0001"), LinkResolution::MissingNode);
        assert_eq!(resolve_link(&g, "not an id"), LinkResolution::Invalid);
        assert_eq!(resolve_link(&g, "p/q:REQ-A-1"), LinkResolution::External);
    }

    fn change_set(status_lines: &str) -> String {
        format!(
            "---\nid: CHG-0001\ntype: change\n{status_lines}---\n# CHG-0001: Tighten timeouts\n"
        )
    }

    // verifies: REQ-CHANGE-0001.S2
    #[test]
    fn change_set_statuses_are_checked() {
        let ok = |lines: &str| codes(&graph(&[("c.md", &change_set(lines))]));
        assert!(ok("status: draft\n").is_empty());
        assert!(ok("status: in-review\n").is_empty());
        assert!(ok("status: reverted\n").is_empty());
        assert_eq!(ok(""), vec!["E012"]);
        assert_eq!(ok("status: finished\n"), vec!["E012"]);
    }

    // verifies: REQ-CHANGE-0002.S1
    #[test]
    fn approved_and_merged_change_sets_need_an_approver() {
        let ok = |lines: &str| codes(&graph(&[("c.md", &change_set(lines))]));
        assert_eq!(ok("status: approved\n"), vec!["E013"]);
        assert_eq!(ok("status: merged\napproved_by: \"  \"\n"), vec!["E013"]);
        assert!(
            ok("status: approved\napproved_by: Ann Lee\napproved_on: \"2026-10-28\"\n").is_empty()
        );
        assert!(ok("status: merged\napproved_by: Ann Lee\n").is_empty());
    }

    #[test]
    fn change_sets_can_link_to_what_they_change() {
        let c =
            "---\nid: CHG-0001\ntype: change\nstatus: draft\nlinks:\n  changes: REQ-A-0001\n---\n";
        let r = "---\nid: REQ-A-0001\ntype: requirement\n---\n### Requirement: X\nIt SHALL.\n\n#### Scenario: S\n";
        assert!(codes(&graph(&[("c.md", c), ("r.md", r)])).is_empty());
    }

    fn change_with(status: &str, tasks: &str) -> String {
        format!(
            "---\nid: CHG-0001\ntype: change\nstatus: {status}\napproved_by: Ann\n---\n# CHG-0001: T\n\n## Tasks\n\n{tasks}"
        )
    }

    const REQ_A: &str = "---\nid: REQ-A-0001\ntype: requirement\n---\n### Requirement: X\nIt SHALL.\n\n#### Scenario: S {#S1}\n- **WHEN** a\n- **THEN** b\n";

    // verifies: REQ-CHANGE-0005.S3
    #[test]
    fn a_task_that_names_what_is_missing_is_warned_about() {
        let run = |tasks: &str| {
            codes(&graph(&[
                ("r.md", REQ_A),
                ("c.md", &change_with("draft", tasks)),
            ]))
        };
        assert!(run("- [ ] 1.1 Do REQ-A-0001.S1 and REQ-A-0001\n").is_empty());
        assert_eq!(run("- [ ] 1.1 Do REQ-A-0002\n"), vec!["W027"]);
        assert_eq!(run("- [ ] 1.1 Do REQ-A-0001.S9\n"), vec!["W027"]);
        // No node of this kind exists, so it is only a word that looks like an ID.
        assert!(run("- [ ] 1.1 Plan TC-POST-040\n").is_empty());
        // A family of IDs, not one: the first part of existing IDs, or a word with no number.
        assert!(run("- [ ] 1.1 Fill the REQ-A table\n").is_empty());
        assert!(run("- [ ] 1.1 Review REQ-BILLING cases\n").is_empty());
    }

    // verifies: REQ-CHANGE-0005.S4
    #[test]
    fn a_merged_change_set_with_open_tasks_is_warned_about() {
        let run =
            |status: &str, tasks: &str| codes(&graph(&[("c.md", &change_with(status, tasks))]));
        assert_eq!(run("merged", "- [x] a\n- [ ] b\n"), vec!["W028"]);
        assert!(run("merged", "- [x] a\n- [x] b\n").is_empty());
        assert!(run("merged", "").is_empty());
        assert!(run("draft", "- [ ] b\n").is_empty());
    }

    // verifies: REQ-FORMAT-0008.S1
    #[test]
    fn requirements_of_one_domain_in_two_folders_are_warned_about() {
        let req = |n: u32| {
            format!(
                "---\nid: REQ-RISK-000{n}\ntype: requirement\n---\n### Requirement: X\nIt SHALL.\n\n#### Scenario: S {{#S1}}\n- **WHEN** a\n- **THEN** b\n"
            )
        };
        let (a, b, c) = (req(1), req(2), req(3));
        let split = codes(&graph(&[
            ("requirements/risk/a.md", &a),
            ("requirements/risks/b.md", &b),
            ("requirements/risks/c.md", &c),
        ]));
        assert_eq!(split, vec!["W029"]);
        let one = codes(&graph(&[
            ("requirements/risks/a.md", &a),
            ("requirements/risks/b.md", &b),
        ]));
        assert!(one.is_empty());
    }

    // verifies: REQ-FORMAT-0010.S3
    #[test]
    fn an_id_without_a_type_is_told_the_type_of_its_family() {
        let hint = |files: &[(&str, &str)]| {
            check(&graph_with_findings(files))
                .into_iter()
                .find(|f| f.code == "W031")
                .unwrap()
                .message
        };
        let bare = ("c.md", "---\nid: US-A-0003\n---\n");
        let story = ("a.md", "---\nid: US-A-0001\ntype: user-story\n---\n");
        let other = ("b.md", "---\nid: US-A-0002\ntype: epic\n---\n");
        assert!(hint(&[story, bare]).contains("`type: user-story`"));
        assert!(!hint(&[bare]).contains("other `US-`"));
        assert!(!hint(&[story, other, bare]).contains("other `US-`"));
    }
}
