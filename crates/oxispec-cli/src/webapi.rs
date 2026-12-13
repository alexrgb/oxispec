//! The JSON API under `/api/v1/`, which the web app reads and any other program may.
//!
//! It is read-only and answers `GET` only. Each route is the answer of a tool of the
//! MCP server (`spec_get`, `spec_search`, `spec_trace`, `spec_status`), so a reader on the
//! web and an agent see the same things, and a token limited to some types is held to the
//! same rules: what it may not read is left out before anything is searched or counted, a
//! node it may not read answers like one that does not exist, and a route that would count
//! the whole project is not offered to it.
//!
//! | route | answer |
//! |---|---|
//! | `/api/v1/tree` | every node the token may read: `id`, `type`, `title`, `status`, `path`, the `project` (its name and revision) and its `languages` |
//! | `/api/v1/nodes/ID` | the node, what links to it, its text and, for a full token, its code and tests |
//! | `/api/v1/search?q=WORDS` | the hits of `oxispec search`; `type`, `status` and `limit` narrow it |
//! | `/api/v1/structure` | the status of the project: counts and coverage, and its `areas` |

use oxispec_core::access::Policy;
use serde_json::{Value, json};

use crate::mcp::Server;

/// A status and a JSON body.
pub struct Reply {
    pub status: u16,
    pub body: Value,
}

/// What the audit log keeps about a request: the route and the node, never the words searched.
pub struct Route {
    pub name: &'static str,
    pub node: Option<String>,
}

fn reply(status: u16, body: Value) -> Reply {
    Reply { status, body }
}

fn failure(status: u16, message: &str) -> Reply {
    reply(status, json!({"error": message}))
}

/// What a missing node, a node the token may not read and an unknown route all say.
fn not_found() -> Reply {
    failure(404, "not found")
}

/// Which route a path names, or `None`.
pub fn route(path: &str) -> Option<Route> {
    let rest = path.strip_prefix("/api/v1/")?;
    let (name, node) = match rest.split_once('/') {
        Some(("nodes", id)) if !id.is_empty() && !id.contains('/') => ("nodes", decode(id, false)),
        Some(_) => return None,
        None => (rest, None),
    };
    let name = match name {
        "nodes" if node.is_some() => "nodes",
        "tree" => "tree",
        "search" => "search",
        "structure" => "structure",
        _ => return None,
    };
    Some(Route { name, node })
}

pub fn answer(server: &Server, route: &Route, query: &str, policy: &Policy) -> Reply {
    match (route.name, &route.node) {
        ("tree", _) => tree(server, policy),
        ("nodes", Some(id)) => node(server, id, policy),
        ("search", _) => search(server, query, policy),
        ("structure", _) => structure(server, policy),
        _ => not_found(),
    }
}

/// The text a tool printed, as JSON, or the reply for the error it stopped with.
fn from_tool(result: anyhow::Result<String>) -> Result<Value, Reply> {
    match result {
        Ok(text) => serde_json::from_str(&text).map_err(|_| failure(500, "the answer is not JSON")),
        Err(e) => {
            let message = e.to_string();
            // A hidden node and a missing one are answered alike.
            if message.starts_with("no node with id") {
                Err(not_found())
            } else {
                Err(failure(400, &message))
            }
        }
    }
}

// spec: REQ-SERVE-0005
fn tree(server: &Server, policy: &Policy) -> Reply {
    let graph = match server.graph(None) {
        Ok(graph) => graph,
        Err(e) => return failure(500, &e.to_string()),
    };
    let mut nodes: Vec<Value> = graph
        .nodes
        .iter()
        .filter(|n| policy.allows(n))
        .map(|n| {
            let title = n
                .title
                .clone()
                .or_else(|| n.requirements.first().map(|r| r.name.clone()));
            json!({
                "id": n.id,
                "type": n.ty,
                "title": title,
                "status": n.status,
                "path": n.path.display().to_string(),
            })
        })
        .collect();
    nodes.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    let (name, revision) = server.project();
    reply(
        200,
        json!({
            "schema_version": oxispec_core::OUTPUT_SCHEMA_VERSION,
            "project": {"name": name, "revision": revision},
            "languages": server.languages(),
            "nodes": nodes,
        }),
    )
}

// spec: REQ-SERVE-0005
fn node(server: &Server, id: &str, policy: &Policy) -> Reply {
    let mut found = match from_tool(server.call("spec_get", &json!({"id": id}), policy)) {
        Ok(found) => found,
        Err(reply) => return reply,
    };
    // The code that implements the node and the tests that verify it. A limited token
    // is not offered the tool, and a project with no `tests` module has nothing to say.
    let code_and_tests = if policy.allows_tool("spec_trace") {
        from_tool(server.call("spec_trace", &json!({"id": id}), policy)).ok()
    } else {
        None
    };
    if let Some(object) = found.as_object_mut() {
        object.insert(
            "schema_version".into(),
            json!(oxispec_core::OUTPUT_SCHEMA_VERSION),
        );
        if let Some(trace) = code_and_tests {
            object.insert("trace".into(), trace);
        }
    }
    reply(200, found)
}

// spec: REQ-SERVE-0005
fn search(server: &Server, query: &str, policy: &Policy) -> Reply {
    let params = parse_query(query);
    let get = |name: &str| {
        params
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.clone())
    };
    let Some(words) = get("q").filter(|q| !q.trim().is_empty()) else {
        return failure(400, "`q` is the words to search for");
    };
    let mut args = json!({"query": words});
    if let Some(limit) = get("limit") {
        let Ok(limit) = limit.parse::<u32>() else {
            return failure(400, "`limit` is a number");
        };
        args["limit"] = json!(limit);
    }
    for name in ["type", "status"] {
        if let Some(value) = get(name) {
            args[name] = json!(value);
        }
    }
    match from_tool(server.call("spec_search", &args, policy)) {
        Ok(hits) => reply(200, hits),
        Err(reply) => reply,
    }
}

// spec: REQ-SERVE-0005
fn structure(server: &Server, policy: &Policy) -> Reply {
    // Counts over the whole project would say how much a limited token cannot see.
    if !policy.allows_tool("spec_status") {
        return not_found();
    }
    let mut status = match from_tool(server.call("spec_status", &json!({}), policy)) {
        Ok(status) => status,
        Err(reply) => return reply,
    };
    // The areas, with their coverage and files: they come from the graph and the code, not the tool.
    if let (Some(object), Ok(graph)) = (status.as_object_mut(), server.graph(None))
        && let Ok(Some(areas)) = crate::areas::areas(server.root(), &graph)
    {
        object.insert("areas".into(), Value::Array(areas));
    }
    reply(200, status)
}

/// `a=1&b=two%20words` as pairs, decoded.
fn parse_query(query: &str) -> Vec<(String, String)> {
    query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .filter_map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            Some((decode(key, true)?, decode(value, true)?))
        })
        .collect()
}

/// The path of a request with `%XX` undone and `+` left as it is.
pub(crate) fn percent_decode(path: &str) -> Option<String> {
    decode(path, false)
}

/// Undoes `%XX`, and `+` when it stands for a space. `None` when the result is not UTF-8.
pub(crate) fn decode(text: &str, plus_is_space: bool) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 3 <= bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok()?;
                out.push(u8::from_str_radix(hex, 16).ok()?);
                i += 3;
            }
            b'%' => return None,
            b'+' if plus_is_space => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests_of_webapi {
    use super::*;

    #[test]
    fn a_route_is_known_by_its_path() {
        assert_eq!(route("/api/v1/tree").unwrap().name, "tree");
        assert_eq!(route("/api/v1/search").unwrap().name, "search");
        assert_eq!(route("/api/v1/structure").unwrap().name, "structure");
        let node = route("/api/v1/nodes/REQ-AUTH-0001").unwrap();
        assert_eq!(
            (node.name, node.node.as_deref()),
            ("nodes", Some("REQ-AUTH-0001"))
        );
        for unknown in [
            "/api/v1/",
            "/api/v1/nodes",
            "/api/v1/nodes/",
            "/api/v1/nodes/a/b",
            "/api/v1/elsewhere",
            "/api/v2/tree",
            "/api/v1",
        ] {
            assert!(route(unknown).is_none(), "{unknown}");
        }
    }

    #[test]
    fn a_query_is_decoded() {
        let pairs = parse_query("q=session+timeout%20%C3%A9&type=requirement&&x");
        assert_eq!(
            pairs,
            vec![
                ("q".to_string(), "session timeout é".to_string()),
                ("type".to_string(), "requirement".to_string()),
                ("x".to_string(), String::new()),
            ]
        );
        // A broken escape or bytes that are not UTF-8 drop the pair rather than guess.
        assert!(parse_query("q=%zz").is_empty());
        assert!(parse_query("q=%4").is_empty());
        assert!(parse_query("q=%FF").is_empty());
        assert_eq!(decode("a+b", false).as_deref(), Some("a+b"));
    }
}
