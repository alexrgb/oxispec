//! Vectors from a command of the operator's own.
//!
//! The command is named in the user's own settings, never in the project: a project cannot make
//! oxispec run a program or send its text anywhere. oxispec runs it without a shell, writes one JSON
//! line `{"id", "kind", "text"}` for each text to its input (`kind` is `section` or `query`) and reads
//! one line `{"id", "vector"}` for each from its output. The model is passed in `OXISPEC_MODEL`.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde::Deserialize;

/// The environment variable that names the file of user settings, in place of the usual one.
pub const SETTINGS_ENV: &str = "OXISPEC_USER_CONFIG";

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct EmbeddingSettings {
    /// The program and its arguments, run without a shell.
    pub command: Vec<String>,
    /// Passed to the command in `OXISPEC_MODEL`. Part of the name of the vectors: another model
    /// makes them again.
    #[serde(default)]
    pub model: Option<String>,
    /// A section found only by its vector is left out when its cosine with the query is lower
    /// than this. Models differ in how they spread, so there is no default.
    #[serde(default)]
    pub min_similarity: Option<f32>,
}

#[derive(Debug, Default, Deserialize)]
struct UserSettings {
    #[serde(default)]
    embedding: Option<EmbeddingSettings>,
}

/// Where the user's own settings are: `$OXISPEC_USER_CONFIG`, else `config.yaml` in `oxispec` of
/// `$XDG_CONFIG_HOME`, `$HOME/.config` or `%APPDATA%`.
pub fn settings_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os(SETTINGS_ENV).filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(p));
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("APPDATA").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("oxispec").join("config.yaml"))
}

/// The embedding settings of the user, if there are any. A file that cannot be read is an error:
/// a mistake in it should not look like no vectors.
pub fn settings() -> Result<Option<EmbeddingSettings>, String> {
    match settings_path() {
        Some(path) => settings_in(&path),
        None => Ok(None),
    }
}

/// The embedding settings in one file.
pub fn settings_in(path: &std::path::Path) -> Result<Option<EmbeddingSettings>, String> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Ok(None);
    };
    let parsed: UserSettings =
        serde_saphyr::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    match parsed.embedding {
        Some(e) if e.command.is_empty() || e.command[0].trim().is_empty() => Err(format!(
            "{}: embedding.command needs the program to run",
            path.display()
        )),
        other => Ok(other),
    }
}

/// What a text is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Section,
    Query,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Section => "section",
            Kind::Query => "query",
        }
    }
}

/// A command that turns texts into vectors.
#[derive(Debug, Clone)]
pub struct Embedder {
    settings: EmbeddingSettings,
}

impl Embedder {
    pub fn new(settings: EmbeddingSettings) -> Embedder {
        Embedder { settings }
    }

    pub fn command(&self) -> &[String] {
        &self.settings.command
    }

    pub fn min_similarity(&self) -> Option<f32> {
        self.settings.min_similarity
    }

    /// The embedder of the user's settings, if they name one.
    pub fn of_user() -> Result<Option<Embedder>, String> {
        Ok(settings()?.map(Embedder::new))
    }

    /// The name vectors are kept under: the command and the model. Another name means they are
    /// made again.
    pub fn name(&self) -> String {
        let command = self.settings.command.join(" ");
        match &self.settings.model {
            Some(m) => format!("{command} | {m}"),
            None => command,
        }
    }

    /// The vectors of `texts`, in the order given, each of length 1.
    pub fn embed(&self, kind: Kind, texts: &[String]) -> Result<Vec<Vec<f32>>, String> {
        if texts.is_empty() {
            return Ok(Vec::new());
        }
        let program = &self.settings.command[0];
        let mut command = Command::new(program);
        command
            .args(&self.settings.command[1..])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        if let Some(model) = &self.settings.model {
            command.env("OXISPEC_MODEL", model);
        }
        let mut child = command
            .spawn()
            .map_err(|e| format!("cannot run the embedding command `{program}`: {e}"))?;
        let mut stdin = child.stdin.take().ok_or("the command has no input")?;
        let lines: Vec<String> = texts
            .iter()
            .enumerate()
            .map(|(i, t)| {
                serde_json::json!({"id": i.to_string(), "kind": kind.name(), "text": t}).to_string()
            })
            .collect();
        // Write on another thread, so a command that answers while it reads cannot block on a full pipe.
        let writer = std::thread::spawn(move || {
            for line in lines {
                if writeln!(stdin, "{line}").is_err() {
                    break;
                }
            }
        });
        let stdout = child.stdout.take().ok_or("the command has no output")?;
        let mut found: HashMap<usize, Vec<f32>> = HashMap::new();
        for line in BufReader::new(stdout).lines() {
            let line = line.map_err(|e| format!("cannot read the embedding command: {e}"))?;
            if line.trim().is_empty() {
                continue;
            }
            let v: serde_json::Value = serde_json::from_str(&line).map_err(|e| {
                format!("the embedding command printed a line that is not JSON: {e}")
            })?;
            if let Some(why) = v["error"].as_str() {
                let _ = child.kill();
                return Err(format!("the embedding command failed: {why}"));
            }
            let id = v["id"]
                .as_str()
                .and_then(|s| s.parse::<usize>().ok())
                .ok_or("the embedding command printed a line with no `id` it was given")?;
            let vector: Vec<f32> = v["vector"]
                .as_array()
                .ok_or("the embedding command printed a line with no `vector`")?
                .iter()
                .map(|x| x.as_f64().map(|f| f as f32))
                .collect::<Option<_>>()
                .ok_or("a `vector` has something that is not a number")?;
            found.insert(id, vector);
        }
        let _ = writer.join();
        let status = child
            .wait()
            .map_err(|e| format!("cannot wait for the embedding command: {e}"))?;
        if !status.success() {
            return Err(format!(
                "the embedding command `{program}` ended with {status}"
            ));
        }
        let mut out = Vec::with_capacity(texts.len());
        let mut dim = None;
        for i in 0..texts.len() {
            let mut v = found
                .remove(&i)
                .ok_or_else(|| format!("the embedding command gave no vector for text {i}"))?;
            if v.is_empty() || v.iter().any(|x| !x.is_finite()) {
                return Err(format!("the vector of text {i} is empty or has no number"));
            }
            if *dim.get_or_insert(v.len()) != v.len() {
                return Err("the vectors have different lengths".into());
            }
            let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
            if norm > 0.0 {
                v.iter_mut().for_each(|x| *x /= norm);
            }
            out.push(v);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings_of(text: &str) -> Result<Option<EmbeddingSettings>, String> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.yaml");
        std::fs::write(&path, text).unwrap();
        settings_in(&path)
    }

    // verifies: REQ-SEARCH-0008.S4
    #[test]
    fn the_command_comes_from_the_settings_of_the_user_and_is_checked() {
        let e = settings_of("embedding:\n  command: [oxispec-embed, ollama]\n  model: bge-m3\n")
            .unwrap()
            .unwrap();
        assert_eq!(e.command, ["oxispec-embed", "ollama"]);
        assert_eq!(Embedder::new(e).name(), "oxispec-embed ollama | bge-m3");
        assert_eq!(settings_of("other: 1\n").unwrap(), None);
        assert!(settings_of("embedding:\n  command: []\n").is_err());
        assert!(settings_of("embedding: [\n").is_err());
        assert_eq!(
            settings_in(std::path::Path::new("/no/such/file.yaml")).unwrap(),
            None
        );
    }

    // verifies: REQ-SEARCH-0008.S5
    #[cfg(unix)]
    #[test]
    fn a_command_that_fails_or_answers_badly_is_an_error_and_not_a_hang() {
        let embedder = |script: &str| {
            Embedder::new(EmbeddingSettings {
                command: vec!["sh".into(), "-c".into(), script.into()],
                model: None,
                min_similarity: None,
            })
        };
        let text = vec!["a".to_string(), "b".to_string()];
        let err = embedder("cat >/dev/null; exit 3")
            .embed(Kind::Query, &text)
            .unwrap_err();
        assert!(err.contains("ended with"), "{err}");
        let err = embedder("cat >/dev/null; echo '{\"id\":\"0\",\"vector\":[1,0]}'")
            .embed(Kind::Query, &text)
            .unwrap_err();
        assert!(err.contains("no vector for text 1"), "{err}");
        let err = embedder("cat >/dev/null; echo '{\"error\":\"no model\"}'")
            .embed(Kind::Query, &text)
            .unwrap_err();
        assert!(err.contains("no model"), "{err}");
        let err = Embedder::new(EmbeddingSettings {
            command: vec!["/no/such/program".into()],
            model: None,
            min_similarity: None,
        })
        .embed(Kind::Query, &text)
        .unwrap_err();
        assert!(err.contains("cannot run"), "{err}");
        let ok = embedder(r#"sed 's/.*"id":"\([0-9]*\)".*/{"id":"\1","vector":[3,4]}/'"#);
        let v = ok.embed(Kind::Section, &text).unwrap();
        assert_eq!(v.len(), 2);
        assert!(
            (v[0][0] - 0.6).abs() < 1e-6 && (v[0][1] - 0.8).abs() < 1e-6,
            "unit length: {v:?}"
        );
    }
}
