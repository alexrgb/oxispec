//! `oxispec export`: the nodes of the project as one JSON document, for a program that needs more
//! than `read --json` gives: every type of node, the links between them, the text, and
//! optionally the code and the tests behind each.

use std::path::Path;

use anyhow::{Context, Result, bail};
use oxispec_core::node::Node;
use oxispec_core::trace::{Annotation, Kind};
use oxispec_core::{Graph, OUTPUT_SCHEMA_VERSION, config, id, index};
use serde_json::{Map, Value, json};

use crate::readdomain;

/// What to export, and where to put it.
pub struct Request<'a> {
    pub ids: &'a [String],
    pub ty: Option<&'a str>,
    pub functionality: Option<&'a str>,
    pub with_trace: bool,
    pub out: Option<&'a Path>,
}

/// Fields of a node that the engine keeps for its own checks. The export has the text and the
/// `blocks` instead.
const INTERNAL: [&str; 10] = [
    "requirements",
    "claims",
    "vocabulary",
    "machines",
    "architecture",
    "entities",
    "headings",
    "body_hash",
    "front_title",
    "front_language",
];

fn slashed(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

// spec: REQ-EXPORT-0002
/// The nodes asked for, in the order of their IDs.
pub fn select<'a>(graph: &'a Graph, request: &Request) -> Result<Vec<&'a Node>> {
    let mut nodes: Vec<&Node> = Vec::new();
    if request.ids.is_empty() {
        nodes.extend(&graph.nodes);
    } else {
        for asked in request.ids {
            let Some(node) = graph.get(asked).or_else(|| graph.get(id::base_of(asked))) else {
                bail!("no node with id {asked}");
            };
            if !nodes.iter().any(|n| n.id == node.id) {
                nodes.push(node);
            }
        }
    }
    if let Some(ty) = request.ty {
        if !graph.nodes.iter().any(|n| n.ty == ty) {
            bail!("no nodes of type `{ty}`");
        }
        nodes.retain(|n| n.ty == ty);
    }
    if let Some(asked) = request.functionality {
        let found = readdomain::functionality(graph, asked);
        if found.is_empty() {
            let names = readdomain::names(graph);
            let known: Vec<&str> = names.iter().map(String::as_str).collect();
            bail!("{}", readdomain::none_found(asked, &known));
        }
        nodes.retain(|n| found.iter().any(|f| f.id == n.id));
    }
    if nodes.is_empty() {
        bail!("nothing matches what was asked for");
    }
    nodes.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(nodes)
}

/// The text of a node: its file without the front matter, or the lines of the part of a document
/// that it is.
fn text_of(root: &Path, node: &Node) -> Result<String> {
    let Some(origin) = &node.origin else {
        return readdomain::body_of(root, node);
    };
    let raw = std::fs::read_to_string(root.join(&node.path))
        .with_context(|| format!("cannot read {}", node.path.display()))?
        .replace("\r\n", "\n");
    let lines: Vec<&str> = raw
        .lines()
        .skip(origin.line.saturating_sub(1))
        .take(origin.end_line.saturating_sub(origin.line) + 1)
        .collect();
    Ok(lines.join("\n"))
}

// spec: REQ-EXPORT-0003
/// The code and the tests that name each node, by the ID of the node.
fn annotations(root: &Path, graph: &Graph) -> Result<Vec<Annotation>> {
    let cfg = config::load(root)?;
    if !cfg.has("tests") {
        bail!("`--with-trace` needs the module `tests`; run `oxispec modules add tests`");
    }
    let mut all = oxispec_core::trace::scan_tree_with(root, &cfg.trace)?.annotations;
    all.extend(oxispec_core::trace::from_links(graph, true));
    Ok(all)
}

fn place(a: &Annotation) -> Value {
    json!({
        "target": a.target,
        "path": slashed(&a.path),
        "line": a.line,
        "symbol": a.symbol,
        "node": a.node,
    })
}

// spec: REQ-EXPORT-0001
fn node_json(
    root: &Path,
    graph: &Graph,
    node: &Node,
    trace: Option<&[Annotation]>,
) -> Result<Value> {
    let Value::Object(mut fields) = serde_json::to_value(node)? else {
        bail!("a node is not an object");
    };
    for key in INTERNAL {
        fields.remove(key);
    }
    let title = node
        .title
        .clone()
        .or_else(|| node.requirements.first().map(|r| r.name.clone()));
    // A field the node does not have is left out; `status` and `title` are always there.
    fields.retain(|key, value| !value.is_null() || key == "status");
    fields.insert("title".into(), json!(title));
    fields.insert("path".into(), json!(slashed(&node.path)));
    let incoming: Vec<Value> = graph
        .incoming(&node.id)
        .iter()
        .map(|(n, kind)| json!({"id": n.id, "kind": kind, "path": slashed(&n.path)}))
        .collect();
    fields.insert("incoming".into(), Value::Array(incoming));
    let text = text_of(root, node)?;
    let blocks = if node.requirements.is_empty() {
        Vec::new()
    } else {
        oxispec_core::parse::requirement_texts(&text)
    };
    fields.insert("blocks".into(), serde_json::to_value(blocks)?);
    fields.insert("text".into(), json!(text));
    if let Some(all) = trace {
        let mine: Vec<&Annotation> = all
            .iter()
            .filter(|a| id::base_of(&graph.canonical(&a.target)) == node.id)
            .collect();
        let of_kind = |kind: Kind| -> Vec<Value> {
            mine.iter()
                .filter(|a| a.kind == kind)
                .map(|a| place(a))
                .collect()
        };
        fields.insert("code".into(), Value::Array(of_kind(Kind::Implements)));
        fields.insert("tests".into(), Value::Array(of_kind(Kind::Verifies)));
    }
    Ok(Value::Object(fields))
}

pub fn export(root: &Path, request: &Request, cache: bool) -> Result<()> {
    config::load(root)?;
    let graph = index::load(root, cache).0;
    let nodes = select(&graph, request)?;
    let trace = if request.with_trace {
        Some(annotations(root, &graph)?)
    } else {
        None
    };
    let mut list = Vec::new();
    for node in nodes {
        list.push(node_json(root, &graph, node, trace.as_deref())?);
    }
    let mut document = Map::new();
    document.insert("schema_version".into(), json!(OUTPUT_SCHEMA_VERSION));
    document.insert("nodes".into(), Value::Array(list));
    let text = serde_json::to_string_pretty(&Value::Object(document))?;
    match request.out {
        Some(file) => {
            if let Some(dir) = file.parent().filter(|d| !d.as_os_str().is_empty()) {
                std::fs::create_dir_all(dir)
                    .with_context(|| format!("cannot create {}", dir.display()))?;
            }
            std::fs::write(file, format!("{text}\n"))
                .with_context(|| format!("cannot write {}", file.display()))?;
            outln!("{}", file.display());
        }
        None => outln!("{text}"),
    }
    Ok(())
}
