//! `oxispec serve`: the MCP server over HTTP, shared by many clients, and
//! `oxispec token`, which manages who may connect.
//!
//! One process holds the graph in memory and answers every client, so a team
//! does not pay for a process and a project load per client. The server is
//! read-only. Each request carries a bearer token; the token decides which
//! nodes and tools the caller sees (see [`oxispec_core::access`]).
//!
//! The transport is the "streamable HTTP" one in its plain form: a client POSTs
//! one JSON-RPC message to `/mcp` and gets one JSON answer, or `202` for a
//! notification. There is no event stream and no session.

use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, anyhow, bail};
use oxispec_core::access::{Policy, Session, Store, TOKEN_PREFIX};
use serde_json::{Value, json};
use tiny_http::{Header, Method, Request, Response, StatusCode};

use crate::mcp::{Server, error};
use crate::webapi;
use crate::webhost::Host;

/// The largest request body.
const MAX_BODY: u64 = 1024 * 1024;
const WORKERS: usize = 4;

pub struct ServeOptions {
    pub listen: String,
    pub behind_tls_proxy: bool,
    pub audit_log: Option<PathBuf>,
}

/// `oxispec web`: the app for the person at this machine.
pub struct WebOptions {
    pub listen: String,
    pub audit_log: Option<PathBuf>,
}

/// How a request proves who it is.
enum Auth {
    /// The tokens of the project, read from their file on each request.
    Tokens,
    /// The one token of this process, which sees everything.
    Session(Session),
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

// ---- tokens ---------------------------------------------------------------

/// A new token: the prefix and 32 random bytes in hex.
fn new_secret() -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| anyhow!("cannot read randomness: {e}"))?;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    Ok(format!("{TOKEN_PREFIX}{hex}"))
}

// spec: REQ-SERVE-0001
pub fn token_add(root: &Path, name: &str, types: Vec<String>, json: bool) -> Result<()> {
    let mut store = Store::load(root)?;
    let secret = new_secret()?;
    let types = (!types.is_empty()).then_some(types);
    store.add(name, types.clone(), &secret, now())?;
    store.save(root)?;
    if json {
        outln!(
            "{}",
            serde_json::to_string_pretty(&json!({"name": name, "types": types, "token": secret}))?
        );
    } else {
        outln!("{secret}");
        eprintln!(
            "token `{name}` created. This is the only time it is shown; the project keeps a hash.{}",
            match &types {
                Some(t) => format!(
                    " It reads only {} nodes, with spec_search and spec_get.",
                    t.join(", ")
                ),
                None => String::new(),
            }
        );
    }
    Ok(())
}

pub fn token_list(root: &Path, json: bool) -> Result<()> {
    let store = Store::load(root)?;
    if json {
        let tokens: Vec<Value> = store
            .tokens
            .iter()
            .map(|t| json!({"name": t.name, "types": t.types, "created": t.created}))
            .collect();
        outln!(
            "{}",
            serde_json::to_string_pretty(&json!({"tokens": tokens}))?
        );
        return Ok(());
    }
    if store.tokens.is_empty() {
        outln!("no tokens; create one with `oxispec token add NAME`");
    }
    for t in &store.tokens {
        let scope = match &t.types {
            Some(types) => format!("only {}", types.join(", ")),
            None => "everything".to_string(),
        };
        outln!("{}  {scope}", t.name);
    }
    Ok(())
}

pub fn token_revoke(root: &Path, name: &str) -> Result<()> {
    let mut store = Store::load(root)?;
    if !store.revoke(name) {
        bail!("no token named `{name}`");
    }
    store.save(root)?;
    outln!("revoked `{name}`; a running server stops accepting it on the next request");
    Ok(())
}

// ---- the server -----------------------------------------------------------

struct Audit(Mutex<std::fs::File>);

impl Audit {
    fn open(path: &Path) -> Result<Audit> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .with_context(|| format!("cannot open the audit log {}", path.display()))?;
        Ok(Audit(Mutex::new(file)))
    }

    /// One JSON line. A failure to write is reported but does not stop the server.
    fn record(&self, entry: Value) {
        let mut file = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Err(e) = writeln!(file, "{entry}") {
            eprintln!("cannot write the audit log: {e}");
        }
    }
}

// spec: REQ-SERVE-0002
// spec: REQ-SERVE-0003
// spec: REQ-SERVE-0004
pub fn serve(root: &Path, options: &ServeOptions) -> Result<()> {
    let addr: SocketAddr = options
        .listen
        .parse()
        .with_context(|| format!("`{}` is not an address like 127.0.0.1:7878", options.listen))?;
    if !addr.ip().is_loopback() && !options.behind_tls_proxy {
        bail!(
            "refusing to listen on {addr}: tokens would cross the network unencrypted. \
             Put a TLS proxy in front and pass --behind-tls-proxy, or listen on 127.0.0.1"
        );
    }
    if Store::load(root)?.tokens.is_empty() {
        bail!("no tokens yet; create one with `oxispec token add NAME`");
    }
    let announce = |bound: SocketAddr, audit_path: &Path| {
        // One line: a program that reads the address and closes the pipe must not find a second.
        eprintln!(
            "serving {} on http://{bound}/mcp (read-only; audit log {}); the web app is at http://{bound}/",
            root.display(),
            audit_path.display()
        );
    };
    run(
        root,
        addr,
        !options.behind_tls_proxy,
        options.audit_log.clone(),
        Auth::Tokens,
        &announce,
        &AtomicBool::new(false),
    )
}

// spec: REQ-WEB-0005
/// Serves the app and the API on this machine only, to whoever has the address with the token
/// that this process made. Nothing is written about the token, and it stops with the process.
pub fn web(root: &Path, options: &WebOptions) -> Result<()> {
    let addr: SocketAddr = options
        .listen
        .parse()
        .with_context(|| format!("`{}` is not an address like 127.0.0.1:7979", options.listen))?;
    if !addr.ip().is_loopback() {
        bail!(
            "`oxispec web` listens on this machine only, and {addr} is not; \
             use `oxispec serve` to share the documentation with a team"
        );
    }
    let secret = new_secret()?;
    let announce = |bound: SocketAddr, _: &Path| {
        eprintln!(
            "serving {} for this machine only (read-only); the token lives as long as this process",
            root.display()
        );
        // The token is in the part of the address after `#`, which a browser does not send.
        outln!("http://{bound}/#token={secret}");
    };
    run(
        root,
        addr,
        true,
        options.audit_log.clone(),
        Auth::Session(Session::new(&secret)),
        &announce,
        &AtomicBool::new(false),
    )
}

// spec: REQ-EXPORT-0004
/// Serves the app and the API on this machine only, as `oxispec web` does, while `body` runs, and
/// stops when it is done. `body` is given the address and the token of the session. The audit log
/// is in a folder of its own that is removed after, so that nothing is left in the project.
pub fn with_session<T>(root: &Path, body: impl FnOnce(SocketAddr, &str) -> Result<T>) -> Result<T> {
    let secret = new_secret()?;
    let scratch = tempfile_dir()?;
    let stop = AtomicBool::new(false);
    let (sender, receiver) = std::sync::mpsc::channel();
    let result = std::thread::scope(|scope| {
        let server = std::thread::Builder::new()
            .stack_size(crate::STACK_BYTES)
            .spawn_scoped(scope, || {
                let announce = |bound: SocketAddr, _: &Path| {
                    let _ = sender.send(bound);
                };
                let started = run(
                    root,
                    "127.0.0.1:0".parse().expect("an address"),
                    true,
                    Some(scratch.join("audit.jsonl")),
                    Auth::Session(Session::new(&secret)),
                    &announce,
                    &stop,
                );
                // If it never listened, `body` must not wait for it.
                drop(sender);
                started
            })
            .expect("a thread can be started");
        let outcome = match receiver.recv() {
            Ok(addr) => body(addr, &secret),
            Err(_) => Err(anyhow!("the server did not start")),
        };
        stop.store(true, Ordering::SeqCst);
        let served = server
            .join()
            .unwrap_or_else(|_| Err(anyhow!("the server stopped")));
        outcome.and_then(|value| served.map(|()| value))
    });
    let _ = std::fs::remove_dir_all(&scratch);
    result
}

/// A new folder in the temporary folder of the system, for what the command alone needs.
fn tempfile_dir() -> Result<PathBuf> {
    let path = std::env::temp_dir().join(format!(
        "oxispec-{}",
        new_secret()?.trim_start_matches("oxs_")
    ));
    std::fs::create_dir_all(&path).with_context(|| format!("cannot create {}", path.display()))?;
    Ok(path)
}

/// The server both commands run: the API and the MCP endpoint, and the files of the app.
/// `announce` says where it listens, once it does.
fn run(
    root: &Path,
    addr: SocketAddr,
    loopback_only: bool,
    audit_log: Option<PathBuf>,
    auth: Auth,
    announce: &dyn Fn(SocketAddr, &Path),
    stop: &AtomicBool,
) -> Result<()> {
    let audit_path = audit_log.unwrap_or_else(|| root.join(".oxispec/server/audit.jsonl"));
    let audit = Audit::open(&audit_path)?;
    let mcp = Server::new(root, true)?;
    let host = Host::new(root, &oxispec_core::config::load(root)?.web)?;
    let http =
        tiny_http::Server::http(addr).map_err(|e| anyhow!("cannot listen on {addr}: {e}"))?;
    // With port 0 the system picks one, so say which.
    let bound = http.server_addr().to_ip().unwrap_or(addr);
    announce(bound, &audit_path);
    let state = State {
        root,
        mcp: &mcp,
        audit: &audit,
        host: &host,
        auth: &auth,
        loopback_only,
    };
    std::thread::scope(|scope| {
        for _ in 0..WORKERS {
            // Handling a call runs a command, which needs more stack than the default.
            std::thread::Builder::new()
                .stack_size(crate::STACK_BYTES)
                .spawn_scoped(scope, || {
                    // Wake now and then to see whether the server was told to stop.
                    while !stop.load(Ordering::SeqCst) {
                        if let Ok(Some(request)) = http.recv_timeout(Duration::from_millis(100)) {
                            state.handle(request);
                        }
                    }
                })
                .expect("a thread can be started");
        }
    });
    Ok(())
}

struct State<'a> {
    root: &'a Path,
    mcp: &'a Server<'a>,
    audit: &'a Audit,
    host: &'a Host,
    auth: &'a Auth,
    /// Only accept requests addressed to localhost, which stops a web page from
    /// reaching the server through a DNS name that points at this machine.
    loopback_only: bool,
}

fn header(request: &Request, name: &str) -> Option<String> {
    request
        .headers()
        .iter()
        .find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(name))
        .map(|h| h.value.as_str().to_string())
}

fn host_is_loopback(host: &str) -> bool {
    let name = match host.strip_prefix('[') {
        Some(rest) => rest.split(']').next().unwrap_or(""),
        None => host.rsplit_once(':').map_or(host, |(name, _)| name),
    };
    matches!(name, "localhost" | "127.0.0.1" | "::1")
}

fn json_header() -> Header {
    Header::from_bytes("Content-Type", "application/json").expect("a header")
}

fn plain(request: Request, status: u16, text: &str) {
    let _ = request.respond(Response::from_string(text).with_status_code(StatusCode(status)));
}

impl State<'_> {
    fn handle(&self, mut request: Request) {
        let peer = request.remote_addr().map(|a| a.to_string());
        let path = request.url().split('?').next().unwrap_or("").to_string();

        if self.loopback_only && !header(&request, "Host").is_some_and(|h| host_is_loopback(&h)) {
            return plain(request, 403, "forbidden host");
        }
        if path == "/health" && *request.method() == Method::Get {
            return plain(request, 200, "ok");
        }
        if path.starts_with("/api/v1") {
            return self.handle_api(request, &path, peer);
        }
        if path != "/mcp" {
            return self.handle_file(request, &path);
        }
        if *request.method() != Method::Post {
            let allow = Header::from_bytes("Allow", "POST").expect("a header");
            let _ = request.respond(
                Response::from_string("use POST")
                    .with_status_code(405)
                    .with_header(allow),
            );
            return;
        }

        let (policy, name) = match self.identify(&request) {
            Ok(who) => who,
            Err(refusal) => return self.refuse(request, refusal, &peer),
        };

        let mut body = String::new();
        let read = request
            .as_reader()
            .take(MAX_BODY + 1)
            .read_to_string(&mut body);
        if read.is_err() {
            return plain(request, 400, "the body is not text");
        }
        if body.len() as u64 > MAX_BODY {
            return plain(request, 413, "the request is too large");
        }

        let reply = match serde_json::from_str::<Value>(&body) {
            Ok(Value::Array(_)) => Some(error(
                Value::Null,
                -32600,
                "batches are not supported; send one message per request",
            )),
            Ok(message) => {
                let reply = self.mcp.handle(&message, &policy);
                self.audit
                    .record(audit_entry(&name, &message, &policy, reply.as_ref()));
                reply
            }
            Err(e) => Some(error(Value::Null, -32700, &format!("parse error: {e}"))),
        };
        let _ = match reply {
            Some(reply) => {
                request.respond(Response::from_string(reply.to_string()).with_header(json_header()))
            }
            None => request.respond(Response::from_string("").with_status_code(202)),
        };
    }
}

impl State<'_> {
    // spec: REQ-WEB-0006
    /// The app, and the themes of the project: a file for a path, to `GET` and `HEAD` only.
    fn handle_file(&self, request: Request, path: &str) {
        let method = request.method().clone();
        if method != Method::Get && method != Method::Head {
            let allow = Header::from_bytes("Allow", "GET, HEAD").expect("a header");
            let _ = request.respond(
                Response::from_string("use GET")
                    .with_status_code(405)
                    .with_header(allow),
            );
            return;
        }
        let Some(asset) = self.host.get(path) else {
            return plain(request, 404, "not found");
        };
        let mut response = Response::from_data(asset.body.into_owned())
            .with_header(Header::from_bytes("Content-Type", asset.content_type).expect("a header"))
            .with_header(Header::from_bytes("Cache-Control", asset.cache).expect("a header"));
        for (name, value) in FILE_HEADERS {
            response = response.with_header(Header::from_bytes(*name, *value).expect("a header"));
        }
        let _ = request.respond(response);
    }
}

/// What every file carries. The app asks the same server for everything and loads nothing from
/// elsewhere, so nothing else is allowed. Styles may be set on an element (a swatch).
const FILE_HEADERS: &[(&str, &str)] = &[
    (
        "Content-Security-Policy",
        "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; \
         base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
    ),
    ("X-Content-Type-Options", "nosniff"),
    ("Referrer-Policy", "no-referrer"),
    ("X-Frame-Options", "DENY"),
];

/// Why a request is turned away before it is read.
enum Refusal {
    /// No token, or one that is not known (or was revoked).
    Unauthenticated,
    /// The file of tokens cannot be read.
    Unreadable,
}

impl State<'_> {
    /// Who is asking. The file is read each time, so a revoked token stops working at once.
    fn identify(&self, request: &Request) -> Result<(Policy, String), Refusal> {
        let presented = header(request, "Authorization")
            .and_then(|v| v.strip_prefix("Bearer ").map(|t| t.trim().to_string()));
        match self.auth {
            Auth::Session(session) => presented
                .as_deref()
                .is_some_and(|t| session.authenticate(t))
                .then(|| (Policy::full(), "web".to_string()))
                .ok_or(Refusal::Unauthenticated),
            Auth::Tokens => {
                let store = Store::load(self.root).map_err(|e| {
                    eprintln!("{e}");
                    Refusal::Unreadable
                })?;
                presented
                    .as_deref()
                    .and_then(|t| store.authenticate(t))
                    .map(|token| (Policy::for_token(token), token.name.clone()))
                    .ok_or(Refusal::Unauthenticated)
            }
        }
    }

    fn refuse(&self, request: Request, refusal: Refusal, peer: &Option<String>) {
        match refusal {
            Refusal::Unreadable => plain(request, 500, "the token file cannot be read"),
            Refusal::Unauthenticated => {
                self.audit.record(json!({
                    "time": now(), "principal": null, "peer": peer, "outcome": "unauthenticated",
                }));
                let challenge = Header::from_bytes("WWW-Authenticate", "Bearer").expect("a header");
                let _ = request.respond(
                    Response::from_string("a valid bearer token is required")
                        .with_status_code(401)
                        .with_header(challenge),
                );
            }
        }
    }

    // spec: REQ-SERVE-0005
    // spec: REQ-SERVE-0006
    /// The read-only JSON API of the web app. The token is checked before the route is
    /// looked at, so a caller with none learns nothing about which routes exist.
    fn handle_api(&self, request: Request, path: &str, peer: Option<String>) {
        let (policy, name) = match self.identify(&request) {
            Ok(who) => who,
            Err(refusal) => return self.refuse(request, refusal, &peer),
        };
        if *request.method() != Method::Get {
            let allow = Header::from_bytes("Allow", "GET").expect("a header");
            let _ = request.respond(
                Response::from_string("use GET")
                    .with_status_code(405)
                    .with_header(allow),
            );
            return;
        }
        let query = request
            .url()
            .split_once('?')
            .map_or("", |(_, q)| q)
            .to_string();
        let route = webapi::route(path);
        let reply = match &route {
            Some(route) => webapi::answer(self.mcp, route, &query, &policy),
            None => webapi::Reply {
                status: 404,
                body: json!({"error": "not found"}),
            },
        };
        let outcome = match reply.status {
            200 => "ok",
            404 => "denied",
            _ => "error",
        };
        self.audit.record(json!({
            "time": now(),
            "principal": name,
            "method": "GET",
            "route": route.as_ref().map(|r| r.name),
            "node": route.as_ref().and_then(|r| r.node.clone()),
            "outcome": outcome,
        }));
        let _ = request.respond(
            Response::from_string(reply.body.to_string())
                .with_status_code(reply.status)
                .with_header(json_header())
                .with_header(Header::from_bytes("Cache-Control", "no-store").expect("a header"))
                .with_header(
                    Header::from_bytes("X-Content-Type-Options", "nosniff").expect("a header"),
                ),
        );
    }
}

/// What to record about a message: who, which method, which tool and node,
/// and how it went. Search words and other arguments are not kept.
fn audit_entry(principal: &str, message: &Value, policy: &Policy, reply: Option<&Value>) -> Value {
    let method = message.get("method").and_then(Value::as_str).unwrap_or("");
    let params = message.get("params");
    let tool = (method == "tools/call")
        .then(|| params.and_then(|p| p.get("name")).and_then(Value::as_str))
        .flatten();
    let node = params
        .and_then(|p| p.get("arguments"))
        .and_then(|a| a.get("id").or_else(|| a.get("ids")))
        .cloned();
    let outcome = match (tool, reply) {
        (Some(t), _) if !policy.allows_tool(t) => "denied",
        (_, Some(r)) if r.get("error").is_some() => "error",
        (_, Some(r)) if r["result"]["isError"] == json!(true) => "error",
        _ => "ok",
    };
    json!({
        "time": now(),
        "principal": principal,
        "method": method,
        "tool": tool,
        "node": node,
        "outcome": outcome,
    })
}

#[cfg(test)]
mod tests_of_server {
    use super::*;

    #[test]
    fn only_localhost_names_are_loopback_hosts() {
        for ok in ["localhost", "localhost:7878", "127.0.0.1:80", "[::1]:7878"] {
            assert!(host_is_loopback(ok), "{ok}");
        }
        for bad in [
            "evil.example",
            "evil.example:7878",
            "127.0.0.1.evil.example",
            "",
        ] {
            assert!(!host_is_loopback(bad), "{bad}");
        }
    }

    #[test]
    fn a_new_secret_has_the_prefix_and_is_different_each_time() {
        let (a, b) = (new_secret().unwrap(), new_secret().unwrap());
        assert!(a.starts_with(TOKEN_PREFIX));
        assert_eq!(a.len(), TOKEN_PREFIX.len() + 64);
        assert_ne!(a, b);
    }
}
