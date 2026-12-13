//! `oxispec export --format pdf`: the print view of the web app, printed by a headless browser.
//!
//! The command serves the app on this machine with a token of its own (see
//! [`server::with_session`]), starts a Chrome, Chromium or Edge with a profile of its own, opens
//! the print view of what was chosen, waits until the view says it is ready, and has the browser
//! print the page to PDF. The browser is spoken to with the DevTools protocol over a WebSocket on
//! the loopback address; the little of WebSocket that needs is here, so no library is added.
//! The sandbox of the browser is left on. See ADR-0011.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use oxispec_core::config;
use oxispec_core::index;
use serde_json::{Value, json};

use crate::export::{self, Request};
use crate::server;

/// How long the browser has to say where it listens.
const START: Duration = Duration::from_secs(30);
/// How long the print view has to become ready.
const READY: Duration = Duration::from_secs(120);

/// What the command is asked for beyond what to print.
pub struct Options<'a> {
    pub browser: Option<&'a Path>,
    pub theme: Option<&'a str>,
}

// spec: REQ-EXPORT-0005
/// The usual places of a browser that can print, in the order they are tried.
fn usual_places() -> Vec<PathBuf> {
    let mut places: Vec<PathBuf> = Vec::new();
    if cfg!(target_os = "macos") {
        for app in [
            "Google Chrome.app/Contents/MacOS/Google Chrome",
            "Chromium.app/Contents/MacOS/Chromium",
            "Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
        ] {
            places.push(Path::new("/Applications").join(app));
        }
    }
    if cfg!(windows) {
        for var in ["ProgramFiles", "ProgramFiles(x86)", "LocalAppData"] {
            if let Some(base) = std::env::var_os(var) {
                for app in [
                    r"Google\Chrome\Application\chrome.exe",
                    r"Chromium\Application\chrome.exe",
                    r"Microsoft\Edge\Application\msedge.exe",
                ] {
                    places.push(Path::new(&base).join(app));
                }
            }
        }
    }
    for name in [
        "google-chrome",
        "google-chrome-stable",
        "chromium",
        "chromium-browser",
        "microsoft-edge",
        "microsoft-edge-stable",
        "chrome",
        "msedge",
    ] {
        places.push(PathBuf::from(name));
    }
    places
}

/// A program by the name it has on the path, or by a path that exists.
fn resolve(program: &Path, root: &Path) -> Option<PathBuf> {
    if program.components().count() > 1 || program.is_absolute() {
        let path = if program.is_absolute() {
            program.to_path_buf()
        } else {
            root.join(program)
        };
        return path.is_file().then_some(path);
    }
    let paths = std::env::var_os("PATH")?;
    let suffixes: &[&str] = if cfg!(windows) {
        &[".exe", ".cmd", ".bat", ""]
    } else {
        &[""]
    };
    std::env::split_paths(&paths).find_map(|dir| {
        suffixes
            .iter()
            .map(|suffix| dir.join(format!("{}{suffix}", program.display())))
            .find(|candidate| candidate.is_file())
    })
}

// spec: REQ-EXPORT-0005
/// The browser to print with: the one named on the command line, else the one the config names,
/// else the first of the usual places. A name that does not lead to a program is an error, not a
/// reason to look elsewhere.
fn find_browser(
    root: &Path,
    flag: Option<&Path>,
    configured: Option<&str>,
    places: &[PathBuf],
) -> Result<PathBuf> {
    if let Some(named) = flag {
        return resolve(named, root)
            .ok_or_else(|| anyhow!("--browser {}: there is no such program", named.display()));
    }
    if let Some(named) = configured {
        return resolve(Path::new(named), root)
            .ok_or_else(|| anyhow!("web: browser: {named}: there is no such program"));
    }
    places
        .iter()
        .find_map(|place| resolve(place, root))
        .ok_or_else(|| {
            anyhow!(
                "no Chrome, Chromium or Edge was found to print the PDF. Name one with \
                 `--browser PATH`, or with `browser:` under `web:` in .oxispec/config.yaml"
            )
        })
}

/// The choice as the address of the print view.
fn print_route(request: &Request, theme: Option<&str>) -> String {
    let mut query: Vec<String> = Vec::new();
    let mut add = |key: &str, value: &str| {
        let mut encoded = String::new();
        for byte in value.bytes() {
            if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
                encoded.push(byte as char);
            } else {
                encoded.push_str(&format!("%{byte:02X}"));
            }
        }
        query.push(format!("{key}={encoded}"));
    };
    if let Some(id) = request.ids.first() {
        add("node", oxispec_core::id::base_of(id));
    }
    if let Some(ty) = request.ty {
        add("type", ty);
    }
    if let Some(area) = request.functionality {
        add("area", area);
    }
    if let Some(theme) = theme {
        add("theme", theme);
    }
    if query.is_empty() {
        "#/print".into()
    } else {
        format!("#/print?{}", query.join("&"))
    }
}

/// Whether a theme can be named: a shipped one, or a folder of the themes of the project.
fn theme_exists(root: &Path, cfg: &config::Config, name: &str) -> bool {
    if ["light", "dark"].contains(&name) {
        return true;
    }
    cfg.web
        .themes
        .as_ref()
        .is_some_and(|dir| root.join(dir).join(name).join("theme.css").is_file())
}

// spec: REQ-EXPORT-0004
pub fn export(root: &Path, request: &Request, options: &Options, cache: bool) -> Result<()> {
    let cfg = config::load(root)?;
    let Some(out) = request.out else {
        bail!("a PDF is not text for the terminal: give the file to write with --out FILE");
    };
    if request.ids.len() > 1 {
        bail!(
            "a PDF is of one node, one type, or one functionality, or the whole project; give one ID"
        );
    }
    if request.with_trace {
        bail!("--with-trace is for the JSON export; the code and the tests are not in a PDF");
    }
    if let Some(theme) = options.theme
        && !theme_exists(root, &cfg, theme)
    {
        bail!(
            "there is no theme `{theme}`; the shipped ones are light and dark, and the project's are in web: themes:"
        );
    }
    let graph = index::load(root, cache).0;
    export::select(&graph, request)?;
    let browser = find_browser(
        root,
        options.browser,
        cfg.web.browser.as_deref(),
        &usual_places(),
    )?;
    let route = print_route(request, options.theme);
    let pdf = server::with_session(root, |addr, secret| {
        print(
            &browser,
            &format!("http://{addr}/"),
            secret,
            &route,
            options.theme,
        )
    })?;
    if let Some(dir) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    }
    // The whole file or none: write beside it, then move it in place.
    let part = out.with_extension("pdf.part");
    std::fs::write(&part, &pdf).with_context(|| format!("cannot write {}", part.display()))?;
    std::fs::rename(&part, out).with_context(|| format!("cannot write {}", out.display()))?;
    outln!("{}", out.display());
    Ok(())
}

/// A browser that is stopped, and its profile removed, whichever way the command ends.
struct Running {
    child: Child,
    profile: PathBuf,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.profile);
    }
}

/// Starts the browser and says where it listens for the DevTools protocol.
fn start(browser: &Path) -> Result<(Running, String)> {
    let profile = std::env::temp_dir().join(format!("oxispec-browser-{}", std::process::id()));
    std::fs::create_dir_all(&profile)
        .with_context(|| format!("cannot create {}", profile.display()))?;
    let mut command = Command::new(browser);
    command
        .arg("--headless=new")
        .arg("--remote-debugging-port=0")
        .arg(format!("--user-data-dir={}", profile.display()))
        .args([
            "--no-first-run",
            "--no-default-browser-check",
            "--disable-extensions",
        ])
        .arg("about:blank")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let child = command
        .spawn()
        .with_context(|| format!("cannot start the browser {}", browser.display()))?;
    let mut running = Running { child, profile };
    let stderr = running.child.stderr.take().expect("stderr is piped");
    let (sender, receiver) = mpsc::channel();
    // The browser says where it listens on its standard error. Read on to the end afterwards, so
    // that it never waits for a reader.
    std::thread::spawn(move || {
        let mut sent = false;
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            if !sent && let Some(url) = line.split("DevTools listening on ").nth(1) {
                let _ = sender.send(url.trim().to_string());
                sent = true;
            }
        }
    });
    match receiver.recv_timeout(START) {
        Ok(url) => Ok((running, url)),
        Err(_) => bail!(
            "the browser {} did not answer: it did not say where it listens for commands",
            browser.display()
        ),
    }
}

/// The page, as a PDF.
fn print(
    browser: &Path,
    base: &str,
    secret: &str,
    route: &str,
    theme: Option<&str>,
) -> Result<Vec<u8>> {
    let (_running, url) = start(browser)?;
    let mut cdp = Cdp::connect(&url)?;
    let target = cdp.call("Target.createTarget", json!({"url": "about:blank"}), None)?;
    let target_id = target["targetId"]
        .as_str()
        .context("the browser opened no page")?
        .to_string();
    let attached = cdp.call(
        "Target.attachToTarget",
        json!({"targetId": target_id, "flatten": true}),
        None,
    )?;
    let session = attached["sessionId"]
        .as_str()
        .context("the browser gave no session")?
        .to_string();
    let session = Some(session.as_str());
    cdp.call("Page.enable", json!({}), session)?;
    // The app takes the token from the address, keeps it for the tab, and removes it.
    cdp.call(
        "Page.navigate",
        json!({"url": format!("{base}#token={secret}")}),
        session,
    )?;
    let deadline = Instant::now() + READY;
    wait(
        &mut cdp,
        session,
        deadline,
        r#"!!document.querySelector('[data-app="shell"]') ? "ready" : "loading""#,
    )?;
    cdp.evaluate(
        session,
        &format!("location.hash = {}", serde_json::to_string(route)?),
    )?;
    let wanted = match theme {
        Some(name) => format!(
            "document.documentElement.dataset.theme === {}",
            serde_json::to_string(name)?
        ),
        None => "true".into(),
    };
    let probe = format!(
        r#"(() => {{
  const view = document.querySelector('[data-app="print"]');
  if (!view) return "loading";
  const state = view.dataset.state;
  if (state !== "ready") return state;
  const styled = [...document.querySelectorAll('link[rel="stylesheet"]')].every((l) => l.sheet);
  return styled && ({wanted}) && document.fonts.status !== "loading" ? "ready" : "loading";
}})()"#
    );
    wait(&mut cdp, session, deadline, &probe)?;
    let printed = cdp.call(
        "Page.printToPDF",
        json!({"printBackground": true, "preferCSSPageSize": true}),
        session,
    )?;
    let data = printed["data"]
        .as_str()
        .context("the browser printed nothing")?;
    let _ = cdp.call("Browser.close", json!({}), None);
    unbase64(data).ok_or_else(|| anyhow!("the browser gave a PDF that cannot be read"))
}

/// Looks at the page until `probe` says `ready`, or gives the reason it never will.
fn wait(cdp: &mut Cdp, session: Option<&str>, deadline: Instant, probe: &str) -> Result<()> {
    let mut last = String::from("nothing");
    loop {
        last = cdp
            .evaluate(session, probe)?
            .as_str()
            .map_or(last, str::to_string);
        match last.as_str() {
            "ready" => return Ok(()),
            "empty" => bail!("there is nothing to print for what was chosen"),
            "refused" => bail!("the app did not accept its own token"),
            "failed" => bail!("the app could not read the documents"),
            _ => {}
        }
        if Instant::now() > deadline {
            bail!(
                "the print view was not ready in {} seconds (it was `{last}`)",
                READY.as_secs()
            );
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The DevTools protocol over one WebSocket.
struct Cdp {
    stream: TcpStream,
    next: u64,
}

impl Cdp {
    fn connect(url: &str) -> Result<Cdp> {
        let rest = url
            .strip_prefix("ws://")
            .context("the browser listens on an address that is not ws://")?;
        let (host, path) = rest.split_once('/').map_or((rest, ""), |(h, p)| (h, p));
        let mut stream = TcpStream::connect(host)
            .with_context(|| format!("cannot connect to the browser at {host}"))?;
        stream.set_read_timeout(Some(READY))?;
        let mut key = [0u8; 16];
        getrandom::fill(&mut key).map_err(|e| anyhow!("cannot read randomness: {e}"))?;
        write!(
            stream,
            "GET /{path} HTTP/1.1\r\nHost: {host}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
             Sec-WebSocket-Key: {}\r\nSec-WebSocket-Version: 13\r\n\r\n",
            base64(&key)
        )?;
        let mut head = Vec::new();
        let mut byte = [0u8; 1];
        while !head.ends_with(b"\r\n\r\n") {
            if stream.read(&mut byte)? == 0 || head.len() > 8192 {
                bail!("the browser closed the connection while it was being opened");
            }
            head.push(byte[0]);
        }
        if !String::from_utf8_lossy(&head).starts_with("HTTP/1.1 101") {
            bail!("the browser did not accept the connection for commands");
        }
        Ok(Cdp { stream, next: 0 })
    }

    fn send(&mut self, text: &str) -> Result<()> {
        let payload = text.as_bytes();
        let mut frame = vec![0x81u8];
        match payload.len() {
            n if n < 126 => frame.push(0x80 | n as u8),
            n if n <= 0xFFFF => {
                frame.push(0x80 | 126);
                frame.extend((n as u16).to_be_bytes());
            }
            n => {
                frame.push(0x80 | 127);
                frame.extend((n as u64).to_be_bytes());
            }
        }
        let mut mask = [0u8; 4];
        getrandom::fill(&mut mask).map_err(|e| anyhow!("cannot read randomness: {e}"))?;
        frame.extend(mask);
        frame.extend(payload.iter().enumerate().map(|(i, b)| b ^ mask[i % 4]));
        self.stream.write_all(&frame)?;
        Ok(())
    }

    /// The next whole text message.
    fn receive(&mut self) -> Result<String> {
        let mut message = Vec::new();
        loop {
            let mut head = [0u8; 2];
            self.stream
                .read_exact(&mut head)
                .context("the browser stopped answering")?;
            let (fin, opcode) = (head[0] & 0x80 != 0, head[0] & 0x0F);
            let mut length = u64::from(head[1] & 0x7F);
            if length == 126 {
                let mut b = [0u8; 2];
                self.stream.read_exact(&mut b)?;
                length = u64::from(u16::from_be_bytes(b));
            } else if length == 127 {
                let mut b = [0u8; 8];
                self.stream.read_exact(&mut b)?;
                length = u64::from_be_bytes(b);
            }
            let mut payload = vec![0u8; usize::try_from(length).context("a message too large")?];
            self.stream.read_exact(&mut payload)?;
            match opcode {
                0 | 1 => message.extend(payload),
                8 => bail!("the browser closed the connection"),
                // A ping is answered by a pong with the same bytes; a pong is not answered.
                9 => {
                    let mut pong = vec![0x8Au8, 0x80 | payload.len().min(125) as u8];
                    pong.extend([0u8; 4]);
                    pong.extend(payload.iter().take(125));
                    self.stream.write_all(&pong)?;
                }
                _ => {}
            }
            if fin && (opcode == 0 || opcode == 1) {
                return String::from_utf8(message)
                    .context("the browser sent text that is not UTF-8");
            }
        }
    }

    /// One command, and its answer; what the browser says meanwhile is passed over.
    fn call(&mut self, method: &str, params: Value, session: Option<&str>) -> Result<Value> {
        self.next += 1;
        let id = self.next;
        let mut message = json!({"id": id, "method": method, "params": params});
        if let Some(session) = session {
            message["sessionId"] = json!(session);
        }
        self.send(&message.to_string())?;
        loop {
            let answer: Value = serde_json::from_str(&self.receive()?)?;
            if answer["id"].as_u64() != Some(id) {
                continue;
            }
            if let Some(error) = answer.get("error") {
                bail!(
                    "the browser refused {method}: {}",
                    error["message"].as_str().unwrap_or("no reason given")
                );
            }
            return Ok(answer["result"].clone());
        }
    }

    /// The value of an expression in the page.
    fn evaluate(&mut self, session: Option<&str>, expression: &str) -> Result<Value> {
        let answer = self.call(
            "Runtime.evaluate",
            json!({"expression": expression, "returnByValue": true}),
            session,
        )?;
        if let Some(why) = answer.get("exceptionDetails") {
            bail!(
                "the page failed: {}",
                why["text"].as_str().unwrap_or("an error")
            );
        }
        Ok(answer["result"]["value"].clone())
    }
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64(bytes: &[u8]) -> String {
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn unbase64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let mut bits = 0u32;
    let mut count = 0;
    for byte in text
        .bytes()
        .filter(|b| *b != b'=' && !b.is_ascii_whitespace())
    {
        let value = ALPHABET.iter().position(|a| *a == byte)? as u32;
        bits = bits << 6 | value;
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
            bits &= (1 << count) - 1;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    // verifies: REQ-EXPORT-0005.S1
    #[test]
    fn no_browser_found_says_how_to_name_one() {
        let dir = std::env::temp_dir();
        let message = find_browser(
            &dir,
            None,
            None,
            &[PathBuf::from("no-such-browser-oxispec")],
        )
        .unwrap_err()
        .to_string();
        assert!(message.contains("--browser PATH"), "{message}");
        assert!(message.contains("`browser:` under `web:`"), "{message}");
    }

    #[test]
    fn base64_round_trips() {
        for bytes in [&b""[..], b"a", b"ab", b"abc", b"abcd", &[0, 255, 128, 7, 9]] {
            assert_eq!(unbase64(&base64(bytes)).unwrap(), bytes);
        }
        assert_eq!(base64(b"Man"), "TWFu");
        assert!(unbase64("a*b").is_none());
    }

    #[test]
    fn the_route_names_what_is_chosen() {
        let ids = vec!["REQ-A-1.S1".to_string()];
        let mut request = Request {
            ids: &ids,
            ty: None,
            functionality: None,
            with_trace: false,
            out: None,
        };
        assert_eq!(print_route(&request, None), "#/print?node=REQ-A-1");
        request.ids = &[];
        request.functionality = Some("my area");
        assert_eq!(
            print_route(&request, Some("dark")),
            "#/print?area=my%20area&theme=dark"
        );
        request.functionality = None;
        assert_eq!(print_route(&request, None), "#/print");
    }
}
