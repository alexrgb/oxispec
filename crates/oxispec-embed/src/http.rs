//! A JSON POST over HTTP or HTTPS (rustls with aws-lc-rs, and the web's root certificates built in).

use std::time::Duration;

/// Posts JSON and returns the body of a 200 response, as text. `headers` are `(name, value)`.
pub fn post_json(url: &str, headers: &[(String, String)], body: &str) -> Result<String, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(300)))
        .http_status_as_error(false)
        .user_agent("oxispec-embed")
        .build()
        .into();
    let mut request = agent.post(url).content_type("application/json");
    for (name, value) in headers {
        request = request.header(name.as_str(), value.as_str());
    }
    let mut response = request
        .send(body)
        .map_err(|e| format!("cannot reach {url}: {e}"))?;
    let status = response.status();
    let text = response
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("cannot read the answer of {url}: {e}"))?;
    if status.as_u16() != 200 {
        // The body says what is wrong: `model "x" not found`.
        return Err(format!(
            "{url} answered {status}: {}",
            text.chars().take(300).collect::<String>()
        ));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    #[test]
    fn https_is_tried_and_a_failed_handshake_is_an_error() {
        // A server that answers in plain text: the TLS handshake fails, and that is an error.
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut hello = [0u8; 64];
            let _ = stream.read(&mut hello);
            let _ = stream.write_all(b"HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\n");
        });
        let err = super::post_json(&format!("https://127.0.0.1:{port}/x"), &[], "{}").unwrap_err();
        assert!(err.starts_with("cannot reach https://"), "{err}");
        handle.join().unwrap();
    }
}
