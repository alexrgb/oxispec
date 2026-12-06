//! Vectors of the sections of the documents, and a search by them.
//!
//! Vectors are derived data under `.oxispec/cache/vectors`: a list of rows (the section each is
//! for, with what a result shows) and a flat file of `f32`, a row after a row. They are made only
//! when asked for, by [`build`]; a search makes the vector of the query and nothing else, and only in
//! a project that has vectors made by the embedder now set.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::embedding::{Embedder, Kind};
use crate::graph::Graph;
use crate::search::{Hit, SearchQuery, SectionRecord, all_sections};

const DIR: &str = ".oxispec/cache/vectors";
const VERSION: u32 = 1;
/// How many sections go to the command at once. A run that stops keeps what was made.
pub const CHUNK: usize = 256;
/// The longest text sent for a section, in characters.
const MAX_TEXT: usize = 6000;
/// The constant of reciprocal rank fusion.
const RRF: f32 = 60.0;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Row {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ty: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub section: String,
    pub part: usize,
    pub line: usize,
    pub hash: String,
}

#[derive(Serialize, Deserialize)]
struct Meta {
    version: u32,
    embedder: String,
    dim: usize,
    rows: Vec<Row>,
}

/// The vectors of a project made by one embedder.
pub struct Store {
    embedder: String,
    dim: usize,
    rows: Vec<Row>,
    data: Vec<f32>,
}

fn dir(root: &Path) -> PathBuf {
    root.join(DIR)
}

impl Store {
    fn empty(embedder: &str) -> Store {
        Store {
            embedder: embedder.to_string(),
            dim: 0,
            rows: Vec::new(),
            data: Vec::new(),
        }
    }

    /// The vectors made by `embedder`, if there are any and they are whole.
    pub fn load(root: &Path, embedder: &str) -> Option<Store> {
        let meta: Meta =
            serde_json::from_slice(&fs::read(dir(root).join("meta.json")).ok()?).ok()?;
        if meta.version != VERSION || meta.embedder != embedder || meta.dim == 0 {
            return None;
        }
        let bytes = fs::read(dir(root).join("vectors.f32")).ok()?;
        if bytes.len() != meta.rows.len() * meta.dim * 4 {
            return None;
        }
        let data = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect();
        Some(Store {
            embedder: meta.embedder,
            dim: meta.dim,
            rows: meta.rows,
            data,
        })
    }

    fn save(&self, root: &Path) -> std::io::Result<()> {
        let folder = dir(root);
        fs::create_dir_all(&folder)?;
        let mut bytes = Vec::with_capacity(self.data.len() * 4);
        for x in &self.data {
            bytes.extend_from_slice(&x.to_le_bytes());
        }
        // The vectors first: a meta file that is newer than its data is the one that never is.
        let temp = folder.join("vectors.f32.tmp");
        fs::write(&temp, bytes)?;
        fs::rename(&temp, folder.join("vectors.f32"))?;
        let meta = Meta {
            version: VERSION,
            embedder: self.embedder.clone(),
            dim: self.dim,
            rows: self.rows.clone(),
        };
        let temp = folder.join("meta.json.tmp");
        fs::write(&temp, serde_json::to_vec(&meta)?)?;
        fs::rename(&temp, folder.join("meta.json"))
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    fn vector(&self, i: usize) -> &[f32] {
        &self.data[i * self.dim..(i + 1) * self.dim]
    }

    fn push(&mut self, row: Row, vector: &[f32]) {
        self.dim = vector.len();
        self.rows.push(row);
        self.data.extend_from_slice(vector);
    }

    /// The best row of each file for a query vector, best first.
    fn nearest(&self, query: &[f32], limit: usize) -> Vec<(usize, f32)> {
        if query.len() != self.dim {
            return Vec::new();
        }
        let mut best: HashMap<&str, (usize, f32)> = HashMap::new();
        for (i, row) in self.rows.iter().enumerate() {
            let score: f32 = self.vector(i).iter().zip(query).map(|(a, b)| a * b).sum();
            let entry = best.entry(row.path.as_str()).or_insert((i, score));
            if score > entry.1 {
                *entry = (i, score);
            }
        }
        let mut all: Vec<(usize, f32)> = best.into_values().collect();
        all.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        all.truncate(limit);
        all
    }
}

fn row_key(path: &str, section: &str, part: usize) -> String {
    format!("{path}\0{section}\0{part}")
}

fn row_of(s: &SectionRecord) -> Row {
    Row {
        path: s.path.clone(),
        id: s.id.clone(),
        ty: s.ty.clone(),
        status: s.status.clone(),
        title: s.title.clone(),
        section: s.section.clone(),
        part: s.part,
        line: s.line,
        hash: s.hash.clone(),
    }
}

/// The text sent for a section: where it is, then what it says.
fn text_of(s: &SectionRecord) -> String {
    let mut text = String::new();
    if let Some(t) = &s.title {
        text.push_str(t);
        text.push('\n');
    }
    if !s.section.is_empty() {
        text.push_str(&s.section);
        text.push('\n');
    }
    text.push('\n');
    text.push_str(&s.text);
    text.chars().take(MAX_TEXT).collect()
}

/// What [`plan`] found: how many sections there are, and how many have no vector or an old one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Plan {
    pub sections: usize,
    pub to_embed: usize,
    pub characters: usize,
}

fn missing<'a>(sections: &'a [SectionRecord], store: &Store) -> Vec<&'a SectionRecord> {
    let have: HashMap<String, &str> = store
        .rows
        .iter()
        .map(|r| (row_key(&r.path, &r.section, r.part), r.hash.as_str()))
        .collect();
    sections
        .iter()
        .filter(|s| have.get(&row_key(&s.path, &s.section, s.part)) != Some(&s.hash.as_str()))
        .collect()
}

/// How many sections need a vector from `embedder`.
pub fn plan(root: &Path, graph: &Graph, embedder: &Embedder) -> Plan {
    let sections = all_sections(root, graph);
    let store =
        Store::load(root, &embedder.name()).unwrap_or_else(|| Store::empty(&embedder.name()));
    let todo = missing(&sections, &store);
    Plan {
        sections: sections.len(),
        to_embed: todo.len(),
        characters: todo.iter().map(|s| text_of(s).chars().count()).sum(),
    }
}

/// What [`build`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Built {
    pub embedded: usize,
    pub kept: usize,
    pub dropped: usize,
}

/// Makes the vectors that are missing or old, and drops those of sections that are gone. The
/// command gets [`CHUNK`] sections at a time and what it made is kept after each, so a run that
/// stops is not lost. `progress` is called with the sections done and to do.
pub fn build(
    root: &Path,
    graph: &Graph,
    embedder: &Embedder,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<Built, String> {
    let sections = all_sections(root, graph);
    let name = embedder.name();
    let old = Store::load(root, &name).unwrap_or_else(|| Store::empty(&name));
    let todo: Vec<&SectionRecord> = missing(&sections, &old);
    let current: HashMap<String, &SectionRecord> = sections
        .iter()
        .map(|s| (row_key(&s.path, &s.section, s.part), s))
        .collect();
    let mut store = Store::empty(&name);
    let mut kept = 0;
    for (i, row) in old.rows.iter().enumerate() {
        let alive = current
            .get(&row_key(&row.path, &row.section, row.part))
            .is_some_and(|s| s.hash == row.hash);
        if alive {
            let v = old.vector(i).to_vec();
            store.push(row.clone(), &v);
            kept += 1;
        }
    }
    let dropped = old.rows.len() - kept;
    let total = todo.len();
    progress(0, total);
    let mut done = 0;
    for chunk in todo.chunks(CHUNK) {
        let texts: Vec<String> = chunk.iter().map(|s| text_of(s)).collect();
        let vectors = embedder.embed(Kind::Section, &texts)?;
        for (section, vector) in chunk.iter().zip(&vectors) {
            if store.dim != 0 && store.dim != vector.len() {
                return Err(format!(
                    "the vectors have {} numbers, and those kept have {}: run again with --rebuild",
                    vector.len(),
                    store.dim
                ));
            }
            store.push(row_of(section), vector);
        }
        store.save(root).map_err(|e| e.to_string())?;
        done += chunk.len();
        progress(done, total);
    }
    if total == 0 && dropped > 0 {
        store.save(root).map_err(|e| e.to_string())?;
    }
    Ok(Built {
        embedded: total,
        kept,
        dropped,
    })
}

/// Removes every vector.
pub fn remove(root: &Path) {
    let _ = fs::remove_dir_all(dir(root));
}

/// Adds the sections nearest in meaning to the results by words, merged by reciprocal rank
/// fusion of the two lists of files. A project with no vectors from the embedder now set gets the
/// results by words as they are.
pub fn fuse(
    root: &Path,
    embedder: &Embedder,
    query: &SearchQuery,
    words: Vec<Hit>,
    limit: usize,
) -> Result<Vec<Hit>, String> {
    let Some(store) = Store::load(root, &embedder.name()).filter(|s| !s.is_empty()) else {
        return Ok(words.into_iter().take(limit).collect());
    };
    let asked = embedder.embed(Kind::Query, std::slice::from_ref(&query.text))?;
    let Some(vector) = asked.first() else {
        return Ok(words.into_iter().take(limit).collect());
    };
    let wanted = |row: &Row| {
        (query.types.is_empty() || row.ty.as_ref().is_some_and(|t| query.types.contains(t)))
            && query
                .status
                .as_ref()
                .is_none_or(|s| row.status.as_ref() == Some(s))
            && root.join(&row.path).exists()
    };
    let near: Vec<(usize, f32)> = store
        .nearest(vector, limit * 4)
        .into_iter()
        .filter(|(i, score)| {
            wanted(&store.rows[*i]) && embedder.min_similarity().is_none_or(|m| *score >= m)
        })
        .take(limit * 2)
        .collect();
    let rrf = |rank: usize| 1.0 / (RRF + rank as f32 + 1.0);
    let mut scored: Vec<(f32, Hit)> = Vec::new();
    let mut by_path: HashMap<String, usize> = HashMap::new();
    for (rank, mut hit) in words.into_iter().enumerate() {
        by_path.insert(hit.path.to_string_lossy().to_string(), scored.len());
        hit.score = rrf(rank);
        scored.push((rrf(rank), hit));
    }
    for (rank, (i, _)) in near.into_iter().enumerate() {
        let row = &store.rows[i];
        match by_path.get(&row.path) {
            Some(&at) => {
                scored[at].0 += rrf(rank);
                scored[at].1.score = scored[at].0;
                // Both lists have it: it is no longer only a partial match.
                scored[at].1.partial = false;
            }
            None => {
                let score = rrf(rank);
                scored.push((
                    score,
                    Hit {
                        id: row.id.clone(),
                        ty: row.ty.clone(),
                        status: row.status.clone(),
                        title: row.title.clone(),
                        path: PathBuf::from(&row.path),
                        section: (!row.section.is_empty()).then(|| row.section.clone()),
                        line: Some(row.line),
                        score,
                        snippet: None,
                        partial: false,
                        semantic: true,
                    },
                ));
            }
        }
    }
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    Ok(scored.into_iter().map(|(_, h)| h).take(limit).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::embedding::EmbeddingSettings;

    /// An embedder that is a shell script: a vector of three counts of words.
    fn script(dir: &Path) -> Embedder {
        let path = dir.join("embed.sh");
        fs::write(
            &path,
            r#"#!/bin/sh
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed 's/.*"id":"\([0-9]*\)".*/\1/')
  a=0; b=0; c=1
  case "$line" in *refund*|*money*) a=5;; esac
  case "$line" in *session*|*login*) b=5;; esac
  printf '{"id":"%s","vector":[%s,%s,%s]}\n' "$id" "$a" "$b" "$c"
done
"#,
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        Embedder::new(EmbeddingSettings {
            command: vec!["sh".into(), path.display().to_string()],
            model: Some("toy".into()),
            min_similarity: None,
        })
    }

    #[cfg(unix)]
    // verifies: REQ-SEARCH-0008.S2
    // verifies: REQ-SEARCH-0008.S3
    #[test]
    fn vectors_are_made_on_request_and_found_by_meaning() {
        let project = tempfile::tempdir().unwrap();
        let root = project.path();
        fs::create_dir_all(root.join("specs")).unwrap();
        fs::write(
            root.join("specs/a.md"),
            "# Payments\n\nThe money goes back to the card.\n",
        )
        .unwrap();
        fs::write(
            root.join("specs/b.md"),
            "# Access\n\nA login ends the session.\n",
        )
        .unwrap();
        let tools = tempfile::tempdir().unwrap();
        let embedder = script(tools.path());
        let graph = Graph::load(root);
        let p = plan(root, &graph, &embedder);
        assert_eq!((p.sections, p.to_embed), (2, 2));
        let query = SearchQuery {
            text: "refund".into(),
            types: Vec::new(),
            status: None,
            limit: 5,
        };
        // Nothing is made by a search.
        let words = crate::search::search(root, &graph, true, false, &query)
            .unwrap()
            .0;
        assert!(words.is_empty());
        assert!(fuse(root, &embedder, &query, words, 5).unwrap().is_empty());
        assert!(!dir(root).exists());
        let built = build(root, &graph, &embedder, &mut |_, _| {}).unwrap();
        assert_eq!((built.embedded, built.kept, built.dropped), (2, 0, 0));
        let words = crate::search::search(root, &graph, true, false, &query)
            .unwrap()
            .0;
        let hits = fuse(root, &embedder, &query, words, 5).unwrap();
        assert_eq!(hits[0].path, PathBuf::from("specs/a.md"), "{hits:?}");
        assert!(hits[0].semantic);
        // Only what changed is made again; a section that is gone is dropped.
        fs::write(
            root.join("specs/b.md"),
            "# Access\n\nA login ends the session at night.\n",
        )
        .unwrap();
        let graph = Graph::load(root);
        assert_eq!(plan(root, &graph, &embedder).to_embed, 1);
        fs::remove_file(root.join("specs/a.md")).unwrap();
        let graph = Graph::load(root);
        let built = build(root, &graph, &embedder, &mut |_, _| {}).unwrap();
        assert_eq!((built.embedded, built.kept, built.dropped), (1, 0, 2));
        // Another model is another set of vectors.
        let other = Embedder::new(EmbeddingSettings {
            model: Some("other".into()),
            ..embedder_settings(&embedder)
        });
        assert_eq!(plan(root, &graph, &other).to_embed, 1);
    }

    #[cfg(unix)]
    fn embedder_settings(e: &Embedder) -> EmbeddingSettings {
        EmbeddingSettings {
            command: e.command().to_vec(),
            model: None,
            min_similarity: None,
        }
    }
}
