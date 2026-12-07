//! A plain HTTP POST with the standard library, for a model on the same machine or network.
//! HTTPS is not supported here.

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

/// `http://host:port/path` as its parts.
fn split(url: &str) -> Result<(String, u16, String), String> {
    if url.starts_with("https://") {
        return Err(format!("{url}: https is not supported by this backend"));
    }
    let rest = url
        .strip_prefix("http://")
        .ok_or_else(|| format!("{url} is not an http:// address"))?;
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) => (h, p.parse().map_err(|_| format!("bad port in {url}"))?),
        None => (authority, 80),
    };
    if host.is_empty() {
        return Err(format!("no host in {url}"));
    }
    Ok((host.to_string(), port, path.to_string()))
}

fn dechunk(body: &[u8]) -> Result<Vec<u8>, String> {
    let cut = || "the chunked body is cut short".to_string();
    let mut out = Vec::new();
    let mut rest = body;
    loop {
        let end = rest.windows(2).position(|w| w == b"\r\n").ok_or_else(cut)?;
        let size_text = std::str::from_utf8(&rest[..end]).map_err(|e| e.to_string())?;
        let size = usize::from_str_radix(size_text.split(';').next().unwrap_or("").trim(), 16)
            .map_err(|_| "bad chunk size".to_string())?;
        rest = &rest[end + 2..];
        if size == 0 {
            return Ok(out);
        }
        if rest.len() < size + 2 {
            return Err(cut());
        }
        out.extend_from_slice(&rest[..size]);
        rest = &rest[size + 2..];
    }
}

/// Posts JSON and returns the body of a 200 response, as text. `headers` are extra header lines.
pub fn post_json(url: &str, headers: &[String], body: &str) -> Result<String, String> {
    let (host, port, path) = split(url)?;
    let addr = (host.as_str(), port)
        .to_socket_addrs()
        .map_err(|e| format!("cannot find {host}: {e}"))?
        .next()
        .ok_or_else(|| format!("cannot find {host}"))?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(5))
        .map_err(|e| format!("cannot connect to {host}:{port}: {e}"))?;
    stream
        .set_read_timeout(Some(Duration::from_secs(300)))
        .map_err(|e| e.to_string())?;
    let mut head = format!(
        "POST {path} HTTP/1.1\r\nHost: {host}\r\nAccept: application/json\r\nUser-Agent: oxispec-embed\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n",
        body.len()
    );
    for h in headers {
        head.push_str(h);
        head.push_str("\r\n");
    }
    head.push_str("\r\n");
    stream
        .write_all(head.as_bytes())
        .and_then(|_| stream.write_all(body.as_bytes()))
        .map_err(|e| format!("cannot send to {url}: {e}"))?;
    let mut raw = Vec::new();
    stream
        .take(256 * 1024 * 1024)
        .read_to_end(&mut raw)
        .map_err(|e| format!("cannot read the answer of {url}: {e}"))?;
    let split_at = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| format!("{url} did not answer with HTTP"))?;
    let head = String::from_utf8_lossy(&raw[..split_at]).to_string();
    let body = &raw[split_at + 4..];
    let first = head.lines().next().unwrap_or("");
    let chunked = head.lines().any(|l| {
        let l = l.to_ascii_lowercase();
        l.starts_with("transfer-encoding:") && l.contains("chunked")
    });
    let body = if chunked {
        dechunk(body)?
    } else {
        body.to_vec()
    };
    let text = String::from_utf8_lossy(&body).to_string();
    if first.split_whitespace().nth(1) != Some("200") {
        // Ollama says what is wrong in the body: `model "x" not found`.
        return Err(format!(
            "{url} answered {first}: {}",
            text.chars().take(300).collect::<String>()
        ));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_split_and_https_is_refused() {
        assert_eq!(
            split("http://localhost:11434/api/embed").unwrap(),
            ("localhost".into(), 11434, "/api/embed".into())
        );
        assert!(split("https://x.example/a").is_err());
    }

    #[test]
    fn a_chunked_body_is_joined() {
        assert_eq!(
            dechunk(b"3\r\nabc\r\n2\r\nde\r\n0\r\n\r\n").unwrap(),
            b"abcde"
        );
    }
}
