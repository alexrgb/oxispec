//! `oxispec-embed BACKEND`: JSON lines of texts in, JSON lines of vectors out.
//!
//! Input, one line each: `{"id": "...", "kind": "section" | "query", "text": "..."}`.
//! Output, one line each: `{"id": "...", "vector": [...]}`. A failure is a line
//! `{"error": "..."}` and a non-zero exit. The model is the environment variable `OXISPEC_MODEL`.

mod http;

use std::io::{BufRead, Write};
use std::process::ExitCode;

/// How many texts one request to a model carries.
const BATCH: usize = 32;

/// A model that turns texts into vectors.
trait Backend {
    fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f64>>, String>;
}

/// A model served by Ollama.
struct Ollama {
    base: String,
    model: String,
}

impl Backend for Ollama {
    fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f64>>, String> {
        let body = serde_json::json!({"model": self.model, "input": texts}).to_string();
        let answer = http::post_json(&format!("{}/api/embed", self.base), &[], &body)?;
        let value: serde_json::Value = serde_json::from_str(&answer)
            .map_err(|e| format!("Ollama did not answer with JSON: {e}"))?;
        if let Some(why) = value["error"].as_str() {
            return Err(format!("Ollama: {why}"));
        }
        let rows = value["embeddings"]
            .as_array()
            .ok_or("Ollama's answer has no `embeddings`")?;
        let vectors: Vec<Vec<f64>> = rows
            .iter()
            .map(|row| {
                row.as_array()
                    .map(|a| a.iter().filter_map(|x| x.as_f64()).collect())
                    .unwrap_or_default()
            })
            .collect();
        if vectors.len() != texts.len() || vectors.iter().any(|v| v.is_empty()) {
            return Err(format!(
                "Ollama gave {} vectors for {} texts",
                vectors.len(),
                texts.len()
            ));
        }
        Ok(vectors)
    }
}

/// A model served by OpenAI, or by anything that speaks its `/embeddings` API.
struct OpenAi {
    base: String,
    model: String,
    key: String,
}

impl Backend for OpenAi {
    fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f64>>, String> {
        let body = serde_json::json!({"model": self.model, "input": texts}).to_string();
        let headers = [("Authorization".to_string(), format!("Bearer {}", self.key))];
        let answer = http::post_json(&format!("{}/embeddings", self.base), &headers, &body)?;
        let value: serde_json::Value = serde_json::from_str(&answer)
            .map_err(|e| format!("the service did not answer with JSON: {e}"))?;
        let rows = value["data"].as_array().ok_or("the answer has no `data`")?;
        // Each row carries its `index`: put them back in the order of the texts.
        let mut vectors: Vec<Vec<f64>> = vec![Vec::new(); texts.len()];
        for (at, row) in rows.iter().enumerate() {
            let i = row["index"].as_u64().map(|i| i as usize).unwrap_or(at);
            let vector: Vec<f64> = row["embedding"]
                .as_array()
                .map(|a| a.iter().filter_map(|x| x.as_f64()).collect())
                .unwrap_or_default();
            if i < vectors.len() {
                vectors[i] = vector;
            }
        }
        if rows.len() != texts.len() || vectors.iter().any(|v| v.is_empty()) {
            return Err(format!(
                "the service gave {} vectors for {} texts",
                rows.len(),
                texts.len()
            ));
        }
        Ok(vectors)
    }
}

/// Reads the lines, asks the backend a batch at a time and writes the answers.
fn run(backend: &dyn Backend, input: impl BufRead, mut output: impl Write) -> Result<(), String> {
    let mut batch: Vec<(String, String)> = Vec::new();
    let flush = |batch: &mut Vec<(String, String)>, output: &mut dyn Write| -> Result<(), String> {
        if batch.is_empty() {
            return Ok(());
        }
        let texts: Vec<String> = batch.iter().map(|(_, t)| t.clone()).collect();
        let vectors = backend.embed(&texts)?;
        for ((id, _), vector) in batch.iter().zip(vectors) {
            writeln!(
                output,
                "{}",
                serde_json::json!({"id": id, "vector": vector})
            )
            .map_err(|e| e.to_string())?;
        }
        output.flush().map_err(|e| e.to_string())?;
        batch.clear();
        Ok(())
    };
    for line in input.lines() {
        let line = line.map_err(|e| e.to_string())?;
        if line.trim().is_empty() {
            continue;
        }
        let v: serde_json::Value =
            serde_json::from_str(&line).map_err(|e| format!("a line of input is not JSON: {e}"))?;
        let id = v["id"]
            .as_str()
            .ok_or("a line of input has no `id`")?
            .to_string();
        let text = v["text"]
            .as_str()
            .ok_or("a line of input has no `text`")?
            .to_string();
        batch.push((id, text));
        if batch.len() >= BATCH {
            flush(&mut batch, &mut output)?;
        }
    }
    flush(&mut batch, &mut output)
}

fn backend(name: &str) -> Result<Box<dyn Backend>, String> {
    let model = std::env::var("OXISPEC_MODEL")
        .ok()
        .filter(|m| !m.is_empty())
        .ok_or("OXISPEC_MODEL names no model: set `embedding.model` in your settings")?;
    match name {
        "ollama" => {
            let host = std::env::var("OLLAMA_HOST").unwrap_or_default();
            let base = match host.trim_end_matches('/') {
                "" => "http://localhost:11434".to_string(),
                h if h.starts_with("http://") || h.starts_with("https://") => h.to_string(),
                h => format!("http://{h}"),
            };
            Ok(Box::new(Ollama { base, model }))
        }
        "openai" => {
            // The key is read from the environment, never from a settings file.
            let key = std::env::var("OPENAI_API_KEY")
                .ok()
                .filter(|k| !k.is_empty())
                .ok_or("OPENAI_API_KEY is not set in the environment of the command")?;
            let base = std::env::var("OPENAI_BASE_URL")
                .ok()
                .filter(|b| !b.is_empty())
                .unwrap_or_else(|| "https://api.openai.com/v1".to_string());
            Ok(Box::new(OpenAi {
                base: base.trim_end_matches('/').to_string(),
                model,
                key,
            }))
        }
        other => Err(format!(
            "`{other}` is not a backend of oxispec-embed (ollama, openai)"
        )),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.as_slice() {
        [name] if name != "--help" && name != "-h" => backend(name).and_then(|b| {
            run(
                b.as_ref(),
                std::io::stdin().lock(),
                std::io::stdout().lock(),
            )
        }),
        _ => {
            println!(
                "usage: oxispec-embed ollama|openai\n\nReads JSON lines {{\"id\", \"kind\", \"text\"}} and writes {{\"id\", \"vector\"}}. The model is OXISPEC_MODEL; Ollama is at OLLAMA_HOST (default http://localhost:11434). OpenAI needs OPENAI_API_KEY in the environment and uses OPENAI_BASE_URL (default https://api.openai.com/v1)."
            );
            return ExitCode::SUCCESS;
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            println!("{}", serde_json::json!({"error": why}));
            eprintln!("oxispec-embed: {why}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Counts;
    impl Backend for Counts {
        fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f64>>, String> {
            Ok(texts.iter().map(|t| vec![t.len() as f64, 1.0]).collect())
        }
    }

    #[test]
    fn each_line_gets_its_vector_in_order_and_batches_are_cut() {
        let mut input = String::new();
        for i in 0..70 {
            input.push_str(&format!(
                "{{\"id\":\"{i}\",\"kind\":\"section\",\"text\":\"{}\"}}\n",
                "x".repeat(i)
            ));
        }
        let mut out = Vec::new();
        run(&Counts, input.as_bytes(), &mut out).unwrap();
        let lines: Vec<serde_json::Value> = String::from_utf8(out)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines.len(), 70);
        assert_eq!(lines[69]["id"], "69");
        assert_eq!(lines[69]["vector"][0], 69.0);
    }

    #[test]
    fn a_line_that_is_not_json_or_has_no_text_is_an_error() {
        let mut out = Vec::new();
        assert!(run(&Counts, "nope\n".as_bytes(), &mut out).is_err());
        assert!(run(&Counts, "{\"id\":\"1\"}\n".as_bytes(), &mut out).is_err());
    }

    #[test]
    fn ollama_is_asked_for_a_batch_and_answers_are_checked() {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let port = server.server_addr().to_ip().unwrap().port();
        let handle = std::thread::spawn(move || {
            for _ in 0..2 {
                let mut request = server.recv().unwrap();
                let mut body = String::new();
                request.as_reader().read_to_string(&mut body).unwrap();
                let sent: serde_json::Value = serde_json::from_str(&body).unwrap();
                assert_eq!(sent["model"], "m");
                let n = sent["input"].as_array().unwrap().len();
                let rows = if request.url() == "/api/embed" && n == 2 {
                    serde_json::json!({"embeddings": [[1.0, 0.0], [0.0, 1.0]]})
                } else {
                    serde_json::json!({"embeddings": [[1.0]]})
                };
                request
                    .respond(tiny_http::Response::from_string(rows.to_string()))
                    .unwrap();
            }
        });
        let ollama = Ollama {
            base: format!("http://127.0.0.1:{port}"),
            model: "m".into(),
        };
        let two = ollama.embed(&["a".into(), "b".into()]).unwrap();
        assert_eq!(two, vec![vec![1.0, 0.0], vec![0.0, 1.0]]);
        let err = ollama
            .embed(&["a".into(), "b".into(), "c".into()])
            .unwrap_err();
        assert!(err.contains("1 vectors for 3 texts"), "{err}");
        handle.join().unwrap();
    }

    #[test]
    fn openai_sends_the_key_and_puts_rows_back_in_order() {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let port = server.server_addr().to_ip().unwrap().port();
        let handle = std::thread::spawn(move || {
            let mut request = server.recv().unwrap();
            assert_eq!(request.url(), "/v1/embeddings");
            let auth = request
                .headers()
                .iter()
                .find(|h| h.field.equiv("Authorization"))
                .map(|h| h.value.to_string());
            assert_eq!(auth.as_deref(), Some("Bearer secret"));
            let mut body = String::new();
            request.as_reader().read_to_string(&mut body).unwrap();
            let sent: serde_json::Value = serde_json::from_str(&body).unwrap();
            assert_eq!(sent["model"], "m");
            let rows = serde_json::json!({"data": [
                {"index": 1, "embedding": [0.0, 1.0]},
                {"index": 0, "embedding": [1.0, 0.0]}
            ]});
            request
                .respond(tiny_http::Response::from_string(rows.to_string()))
                .unwrap();
            let request = server.recv().unwrap();
            request
                .respond(
                    tiny_http::Response::from_string("{\"error\":{\"message\":\"bad key\"}}")
                        .with_status_code(401),
                )
                .unwrap();
        });
        let openai = OpenAi {
            base: format!("http://127.0.0.1:{port}/v1"),
            model: "m".into(),
            key: "secret".into(),
        };
        let got = openai.embed(&["a".into(), "b".into()]).unwrap();
        assert_eq!(got, vec![vec![1.0, 0.0], vec![0.0, 1.0]]);
        let err = openai.embed(&["a".into()]).unwrap_err();
        assert!(err.contains("401") && err.contains("bad key"), "{err}");
        handle.join().unwrap();
    }
}
