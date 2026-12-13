//! Full-text search over the nodes, with tantivy.
//!
//! The index is derived: it lives under `.oxispec/cache/search`, is brought
//! up to date from the graph on every search (only changed nodes are read
//! again), and can be deleted at any time. Without a cache it is built in
//! memory.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use serde::{Deserialize, Serialize};
use tantivy::collector::TopDocs;
use tantivy::query::{BooleanQuery, Occur, Query, QueryParser, TermQuery};
use tantivy::schema::{
    Field, IndexRecordOption, STORED, STRING, Schema, TEXT, TantivyDocument, TextFieldIndexing,
    TextOptions, Value,
};
use tantivy::snippet::SnippetGenerator;
use tantivy::{Index, IndexReader, IndexWriter, Term, doc};

use crate::finding::Finding;
use crate::graph::Graph;
use crate::node::Node;
use crate::parse::split_frontmatter;

mod language;
pub mod words;
use language::{Kind, Languages};

/// Where the index lives, relative to the project root.
pub const SEARCH_DIR: &str = ".oxispec/cache/search";
const MANIFEST: &str = "manifest.json";
const WRITER_MEMORY: usize = 50_000_000;
/// Bump when the fields or what is stored in them change.
const SEARCH_VERSION: u32 = 4;
/// A section longer than this many characters is split at blank lines.
const CHUNK: usize = 2000;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("search index: {0}")]
    Index(String),
    #[error("search index: {0}")]
    Io(#[from] std::io::Error),
}

impl From<tantivy::TantivyError> for Error {
    fn from(e: tantivy::TantivyError) -> Self {
        Error::Index(e.to_string())
    }
}

/// What to look for.
#[derive(Debug, Clone)]
pub struct SearchQuery {
    pub text: String,
    /// Only nodes of one of these types, for example `requirement`. Empty: any.
    /// This narrows the index query itself, so nothing else is ranked or counted.
    pub types: Vec<String>,
    pub status: Option<String>,
    pub limit: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct Hit {
    /// The ID of the node the file is. A document that is not a node has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The type of the node. A document that is not a node has none.
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub ty: Option<String>,
    pub status: Option<String>,
    pub title: Option<String>,
    pub path: PathBuf,
    /// The headings that lead to the section, joined by ` > `. Empty before the first heading.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    /// The line of the file where the section starts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    pub score: f32,
    /// A piece of the text around the match, with the matched words in `**`.
    pub snippet: Option<String>,
    /// The node has some of the words asked for, not all of them. These come after
    /// every node that has all of them.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub partial: bool,
    /// Found by the meaning of the query, with vectors, and not by its words.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub semantic: bool,
}

/// How much of the index had to be redone for this search.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SyncStats {
    pub added: usize,
    pub updated: usize,
    pub removed: usize,
    pub unchanged: usize,
}

impl SyncStats {
    pub fn changed(&self) -> usize {
        self.added + self.updated + self.removed
    }
}

#[derive(Clone)]
struct Fields {
    path: Field,
    id: Field,
    ids: Field,
    ty: Field,
    status: Field,
    /// The title that is shown. Stored, not searched: `head_*` hold the words of titles.
    title: Field,
    /// The headings that lead to the section. Stored, not searched.
    section: Field,
    /// Where the section starts.
    line: Field,
    /// The language the file is in.
    lang: Field,
    /// The title and the other names of the node, as written, in every language.
    head_raw: Field,
    /// The text of the section, as written. It is what is stored and shown.
    body_raw: Field,
    /// The same, split into pairs of characters, for a script written without spaces.
    head_pairs: Field,
    body_pairs: Field,
    /// The parts of names from code in the text: `refund` and `payment` of `refundPayment`.
    parts: Field,
    /// The same text reduced to stems, for each language of the documents that has a stemmer.
    stems: Vec<StemFields>,
    /// Related words an agent wrote, for each language that is configured.
    related: Vec<(String, Field)>,
}

#[derive(Clone)]
struct StemFields {
    code: String,
    head: Field,
    body: Field,
}

/// Searched with an analyzer, not stored.
fn analyzed(tokenizer: &str) -> TextOptions {
    TextOptions::default().set_indexing_options(
        TextFieldIndexing::default()
            .set_tokenizer(tokenizer)
            .set_index_option(IndexRecordOption::WithFreqsAndPositions),
    )
}

fn schema(languages: &Languages) -> (Schema, Fields) {
    let mut builder = Schema::builder();
    let shown = || TextOptions::default().set_stored();
    let mut fields = Fields {
        path: builder.add_text_field("path", STRING | STORED),
        id: builder.add_text_field("id", STRING | STORED),
        ids: builder.add_text_field("ids", TEXT),
        ty: builder.add_text_field("type", STRING | STORED),
        status: builder.add_text_field("status", STRING | STORED),
        title: builder.add_text_field("title", shown()),
        section: builder.add_text_field("section", shown()),
        line: builder.add_u64_field("line", STORED),
        lang: builder.add_text_field("lang", STRING | STORED),
        head_raw: builder.add_text_field("head_raw", analyzed(language::RAW)),
        body_raw: builder.add_text_field("body_raw", analyzed(language::RAW).set_stored()),
        head_pairs: builder.add_text_field("head_pairs", analyzed(language::PAIRS)),
        body_pairs: builder.add_text_field("body_pairs", analyzed(language::PAIRS)),
        parts: builder.add_text_field("parts", analyzed(language::RAW)),
        stems: Vec::new(),
        related: Vec::new(),
    };
    for code in &languages.all {
        if matches!(language::kind(code), Kind::Stemmed(_))
            && !fields.stems.iter().any(|s| s.code == *code)
        {
            let name = language::stem_name(code);
            fields.stems.push(StemFields {
                code: code.clone(),
                head: builder.add_text_field(&format!("head_{code}"), analyzed(&name)),
                body: builder.add_text_field(&format!("body_{code}"), analyzed(&name)),
            });
        }
    }
    for code in &languages.all {
        let tokenizer = match language::kind(code) {
            Kind::Stemmed(_) => language::stem_name(code),
            Kind::Words => language::RAW.to_string(),
            Kind::NoSpaces => language::PAIRS.to_string(),
        };
        let field = builder.add_text_field(&format!("related_{code}"), analyzed(&tokenizer));
        fields.related.push((code.clone(), field));
    }
    (builder.build(), fields)
}

/// What the index knew about each file when it was last updated.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Manifest {
    version: u32,
    engine: String,
    /// The languages of the documents the index was made for.
    #[serde(default)]
    languages: String,
    /// Path to a signature of the node that was indexed.
    files: BTreeMap<String, String>,
}

impl Manifest {
    fn current(files: BTreeMap<String, String>, languages: &str) -> Manifest {
        Manifest {
            version: SEARCH_VERSION,
            engine: tantivy::version_string().to_string(),
            languages: languages.to_string(),
            files,
        }
    }

    fn is_current(&self, languages: &str) -> bool {
        self.version == SEARCH_VERSION
            && self.engine == tantivy::version_string()
            && self.languages == languages
    }
}

/// Changes when anything the index holds about the node changes.
fn signature(node: &Node) -> String {
    let titles = format!(
        "{}\0{}\0{}",
        node.title.as_deref().unwrap_or(""),
        node.front_title.as_deref().unwrap_or(""),
        node.front_language.as_deref().unwrap_or("")
    );
    let text = format!(
        "{}\0{}\0{}\0{}\0{}\0{}\0{}",
        node.id,
        node.aliases.join(" "),
        node.ty,
        node.status.as_deref().unwrap_or(""),
        titles,
        node.owner.as_deref().unwrap_or(""),
        node.body_hash
    );
    blake3::hash(text.as_bytes()).to_hex().to_string()
}

fn key(node: &Node) -> String {
    node.path.to_string_lossy().replace('\\', "/")
}

fn read_manifest(dir: &Path, languages: &str) -> Option<Manifest> {
    let text = fs::read_to_string(dir.join(MANIFEST)).ok()?;
    serde_json::from_str::<Manifest>(&text)
        .ok()
        .filter(|m| m.is_current(languages))
}

fn write_manifest(dir: &Path, manifest: &Manifest) -> Result<(), Error> {
    let temporary = dir.join(format!("{MANIFEST}.tmp"));
    let text = serde_json::to_string(manifest).map_err(|e| Error::Index(e.to_string()))?;
    fs::write(&temporary, text)?;
    fs::rename(&temporary, dir.join(MANIFEST))?;
    Ok(())
}

/// Opens the stored index, or makes an empty one. `None` for the manifest
/// means the index is new or was thrown away.
fn open(
    dir: &Path,
    schema: &Schema,
    languages: &Languages,
    rebuild: bool,
) -> Result<(Index, Option<Manifest>), Error> {
    if rebuild {
        let _ = fs::remove_dir_all(dir);
    }
    if let Some(manifest) = read_manifest(dir, &languages.signature)
        && let Ok(index) = Index::open_in_dir(dir.join("index"))
    {
        language::register(&index, &languages.all);
        return Ok((index, Some(manifest)));
    }
    let _ = fs::remove_dir_all(dir);
    fs::create_dir_all(dir.join("index"))?;
    let index = Index::create_in_dir(dir.join("index"), schema.clone())?;
    language::register(&index, &languages.all);
    Ok((index, None))
}

/// The text of a file after its frontmatter, the number of its first line, and the `language:`
/// its frontmatter gives.
fn read_body(root: &Path, path: &str) -> (String, usize, Option<String>) {
    let text = fs::read_to_string(root.join(path)).unwrap_or_default();
    match split_frontmatter(&text) {
        Some((yaml, body, before)) => {
            let language = yaml.lines().find_map(|l| {
                let value = l.strip_prefix("language:")?;
                let value = value.trim().trim_matches(|c| c == '"' || c == '\'');
                (!value.is_empty()).then(|| value.to_string())
            });
            (body.to_string(), before + 1, language)
        }
        None => (text, 1, None),
    }
}

/// A part of a document: the headings that lead to it, the line it starts at, its text.
struct Section {
    trail: Vec<String>,
    /// Which of the sections with the same headings this is: 0, unless a long one was cut.
    part: usize,
    line: usize,
    text: String,
}

/// The sections of a document: one for each heading, and one for what comes before the first
/// heading. A `#` inside a code fence is not a heading. A section longer than [`CHUNK`]
/// characters is split at blank lines.
fn sections(body: &str, first_line: usize) -> Vec<Section> {
    let mut out = Vec::new();
    let mut trail: Vec<(usize, String)> = Vec::new();
    let mut lines: Vec<(usize, &str)> = Vec::new();
    let mut fenced = false;
    let mut flush = |trail: &[(usize, String)], lines: &mut Vec<(usize, &str)>| {
        if lines.iter().all(|(_, l)| l.trim().is_empty()) {
            lines.clear();
            return;
        }
        let names: Vec<String> = trail.iter().map(|(_, t)| t.clone()).collect();
        let mut chunk = String::new();
        let mut chunk_line = lines[0].0;
        let mut paragraph = String::new();
        let mut paragraph_line = lines[0].0;
        let mut pieces: Vec<(usize, String)> = Vec::new();
        for (n, line) in lines.iter() {
            if line.trim().is_empty() {
                if !paragraph.is_empty() {
                    pieces.push((paragraph_line, std::mem::take(&mut paragraph)));
                }
                continue;
            }
            if paragraph.is_empty() {
                paragraph_line = *n;
            } else {
                paragraph.push('\n');
            }
            paragraph.push_str(line);
        }
        if !paragraph.is_empty() {
            pieces.push((paragraph_line, paragraph));
        }
        for (n, piece) in pieces {
            if !chunk.is_empty() && chunk.len() + piece.len() > CHUNK {
                out.push(Section {
                    trail: names.clone(),
                    part: 0,
                    line: chunk_line,
                    text: std::mem::take(&mut chunk),
                });
            }
            if chunk.is_empty() {
                chunk_line = n;
            } else {
                chunk.push_str("\n\n");
            }
            chunk.push_str(&piece);
        }
        if !chunk.is_empty() {
            out.push(Section {
                trail: names,
                part: 0,
                line: chunk_line,
                text: chunk,
            });
        }
        lines.clear();
    };
    for (i, line) in body.lines().enumerate() {
        let n = first_line + i;
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            fenced = !fenced;
        }
        let level = line.chars().take_while(|c| *c == '#').count();
        let is_heading = !fenced
            && (1..=6).contains(&level)
            && line[level..].chars().next().is_none_or(char::is_whitespace);
        if is_heading {
            flush(&trail, &mut lines);
            while trail.last().is_some_and(|(l, _)| *l >= level) {
                trail.pop();
            }
            trail.push((
                level,
                line[level..]
                    .trim()
                    .trim_end_matches('#')
                    .trim()
                    .to_string(),
            ));
        }
        lines.push((n, line));
    }
    flush(&trail, &mut lines);
    let mut seen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for section in &mut out {
        let count = seen.entry(section.trail.join(" > ")).or_insert(0);
        section.part = *count;
        *count += 1;
    }
    out
}

/// The parts of the names in a text that are written as one word: `refund` and `payment` for
/// `refundPayment`, `http` and `server` for `HTTPServer`. A name with one part adds nothing, and
/// `snake_case` needs no help, because the tokenizer already splits it.
fn name_parts(text: &str) -> String {
    let mut out = String::new();
    for word in text.split(|c: char| !c.is_alphanumeric()) {
        let chars: Vec<char> = word.chars().collect();
        let mut parts = 1;
        let mut start = 0;
        let mut found = String::new();
        for i in 1..chars.len() {
            let (before, here) = (chars[i - 1], chars[i]);
            let next_lower = chars.get(i + 1).is_some_and(|c| c.is_lowercase());
            let breaks = (before.is_lowercase() && here.is_uppercase())
                || (before.is_alphabetic() && here.is_numeric())
                || (before.is_numeric() && here.is_alphabetic())
                || (before.is_uppercase() && here.is_uppercase() && next_lower);
            if breaks {
                found.extend(chars[start..i].iter());
                found.push(' ');
                start = i;
                parts += 1;
            }
        }
        if parts > 1 {
            found.extend(chars[start..].iter());
            out.push_str(&found);
            out.push(' ');
        }
    }
    out
}

/// What is shown as the title: the heading, else the `title:`, else the first requirement; for a
/// document that is not a node, its first heading, else its file name.
fn shown_title(node: Option<&Node>, parts: &[Section], path: &str) -> Option<String> {
    match node {
        Some(n) => n
            .title
            .clone()
            .or_else(|| n.front_title.clone())
            .or_else(|| n.requirements.first().map(|r| r.name.clone())),
        None => parts
            .iter()
            .find_map(|s| s.trail.first().filter(|t| !t.is_empty()).cloned())
            .or_else(|| {
                Path::new(path)
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
            }),
    }
}

/// A section of a searched file, with what a result needs to show it.
#[derive(Debug, Clone)]
pub struct SectionRecord {
    pub path: String,
    pub id: Option<String>,
    pub ty: Option<String>,
    pub status: Option<String>,
    pub title: Option<String>,
    pub section: String,
    pub part: usize,
    pub line: usize,
    /// The hash of the text, as in [`words::hash`].
    pub hash: String,
    pub text: String,
}

/// Every section of every searched file: the nodes and the documents beside them.
pub fn all_sections(root: &Path, graph: &Graph) -> Vec<SectionRecord> {
    let nodes: std::collections::HashMap<String, &Node> =
        graph.nodes.iter().map(|n| (key(n), n)).collect();
    let mut out = Vec::new();
    for path in searched_files(root, graph) {
        let (body, first_line, _) = read_body(root, &path);
        let node = nodes.get(&path).copied();
        let parts = sections(&body, first_line);
        let title = shown_title(node, &parts, &path);
        for section in parts {
            out.push(SectionRecord {
                path: path.clone(),
                id: node.map(|n| n.id.clone()),
                ty: node.map(|n| n.ty.clone()),
                status: node.and_then(|n| n.status.clone()),
                title: title.clone(),
                section: section.trail.join(" > "),
                part: section.part,
                line: section.line,
                hash: words::hash(&section.text),
                text: section.text,
            });
        }
    }
    out
}

/// Indexes one file, a section at a time. `node` is the node the file is, if it is one.
fn add(
    writer: &IndexWriter,
    fields: &Fields,
    languages: &Languages,
    root: &Path,
    path: &str,
    node: Option<&Node>,
) -> Result<(), Error> {
    writer.delete_term(Term::from_field_text(fields.path, path));
    let (body, first_line, written) = read_body(root, path);
    let language = languages.of_file(
        path,
        node.and_then(|n| n.front_language.as_deref())
            .or(written.as_deref()),
    );
    let stems = fields.stems.iter().find(|s| s.code == language);
    let related = words::read(root, path);
    let parts_of_file = sections(&body, first_line);
    // What is shown as the title: the heading, else the `title:`, else the first requirement;
    // for a document that is not a node, its first heading, else its file name.
    let shown = shown_title(node, &parts_of_file, path);
    let mut names: Vec<&str> = Vec::new();
    if let Some(n) = node {
        names.extend(n.requirements.iter().map(|r| r.name.as_str()));
        names.extend(n.front_title.as_deref());
    }
    let names = names.join(" ");
    let ids = match node {
        Some(n) => format!("{} {} {}", n.id, n.aliases.join(" "), n.path.display()),
        None => path.to_string(),
    };
    let sections = if parts_of_file.is_empty() {
        vec![Section {
            trail: Vec::new(),
            part: 0,
            line: first_line,
            text: String::new(),
        }]
    } else {
        parts_of_file
    };
    for section in sections {
        let heading = section.trail.join(" > ");
        let mut document = doc!(
            fields.path => path,
            fields.ids => ids.clone(),
            fields.body_raw => section.text.clone(),
            fields.line => section.line as u64,
            fields.lang => language.clone(),
        );
        if let Some(n) = node {
            document.add_text(fields.id, &n.id);
            document.add_text(fields.ty, &n.ty);
            if let Some(status) = &n.status {
                document.add_text(fields.status, status);
            }
        }
        if let Some(title) = &shown {
            document.add_text(fields.title, title);
        }
        if !heading.is_empty() {
            document.add_text(fields.section, &heading);
        }
        // What is searched as the head of the section: the title, the names, the headings.
        let head = format!("{} {names} {heading}", shown.as_deref().unwrap_or(""));
        document.add_text(fields.head_raw, &head);
        if language::has_pairs(&head) {
            document.add_text(fields.head_pairs, &head);
        }
        if language::has_pairs(&section.text) {
            document.add_text(fields.body_pairs, &section.text);
        }
        if let Some(s) = stems {
            document.add_text(s.head, &head);
            document.add_text(s.body, &section.text);
        }
        let trail = heading.as_str();
        for (code, entry) in &related {
            if entry.section == trail
                && entry.part == section.part
                && let Some((_, field)) = fields.related.iter().find(|(c, _)| c == code)
            {
                document.add_text(*field, entry.words.join(" "));
            }
        }
        let parts = name_parts(&format!(
            "{} {heading} {}",
            shown.as_deref().unwrap_or(""),
            section.text
        ));
        if !parts.is_empty() {
            document.add_text(fields.parts, parts);
        }
        writer.add_document(document)?;
    }
    Ok(())
}

/// The markdown documents below `docs_dir` that are not nodes and that `ignore:` does not leave out.
fn documents(root: &Path, graph: &Graph) -> Vec<(PathBuf, String)> {
    let docs = crate::config::load(root)
        .map(|c| c.docs_dir)
        .unwrap_or_else(|_| crate::config::LEGACY_DOCS_DIR.to_string());
    let prefix = format!("{}/", docs.trim_end_matches('/'));
    let nodes: std::collections::HashSet<String> = graph.nodes.iter().map(key).collect();
    crate::index::walk(root)
        .into_iter()
        .filter(|(_, k)| k.starts_with(&prefix) && !nodes.contains(k))
        .collect()
}

/// A section and one language to write related words for it in.
#[derive(Debug, Clone, Serialize)]
pub struct WordsWanted {
    pub path: String,
    /// The language to write the words in.
    pub language: String,
    /// The language the section is written in.
    pub section_language: String,
    /// The headings that lead to the section, joined by ` > `.
    pub section: String,
    pub part: usize,
    pub line: usize,
    /// The hash of the text. It goes back with the words.
    pub hash: String,
    /// `missing`, `old` (written for another text of the section) or `current`.
    pub state: &'static str,
    pub text: String,
}

/// Words an agent wrote for a section.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct NewWords {
    pub path: String,
    pub language: String,
    #[serde(default)]
    pub section: String,
    #[serde(default)]
    pub part: usize,
    pub hash: String,
    pub words: Vec<String>,
}

/// Every file that is searched: the nodes and the documents beside them.
fn searched_files(root: &Path, graph: &Graph) -> Vec<String> {
    let mut out: Vec<String> = graph.nodes.iter().map(key).collect();
    out.extend(documents(root, graph).into_iter().map(|(_, p)| p));
    out.sort();
    out.dedup();
    out
}

/// What related words each section has in each language that is configured.
pub fn words_scan(root: &Path, graph: &Graph) -> Vec<WordsWanted> {
    let languages = Languages::of_project(root);
    let fronts: std::collections::HashMap<String, Option<String>> = graph
        .nodes
        .iter()
        .map(|n| (key(n), n.front_language.clone()))
        .collect();
    let mut out = Vec::new();
    for path in searched_files(root, graph) {
        let (body, first_line, written) = read_body(root, &path);
        let own = languages.of_file(
            &path,
            fronts
                .get(&path)
                .and_then(|l| l.as_deref())
                .or(written.as_deref()),
        );
        let related = words::read(root, &path);
        for section in sections(&body, first_line) {
            let heading = section.trail.join(" > ");
            let hash = words::hash(&section.text);
            for code in &languages.all {
                let state = match related
                    .iter()
                    .find(|(c, e)| c == code && e.section == heading && e.part == section.part)
                {
                    None => "missing",
                    Some((_, e)) if e.hash != hash => "old",
                    Some(_) => "current",
                };
                out.push(WordsWanted {
                    path: path.clone(),
                    language: code.clone(),
                    section_language: own.clone(),
                    section: heading.clone(),
                    part: section.part,
                    line: section.line,
                    hash: hash.clone(),
                    state,
                    text: section.text.clone(),
                });
            }
        }
    }
    out
}

/// Keeps the words an agent wrote, after checking that each is for a section that exists as it
/// is now. Returns how many were kept; nothing is written when one is refused.
pub fn words_add(root: &Path, graph: &Graph, items: &[NewWords]) -> Result<usize, Error> {
    let languages = Languages::of_project(root);
    let files = searched_files(root, graph);
    let mut current: std::collections::HashMap<(String, String, usize), String> =
        std::collections::HashMap::new();
    let mut loaded: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut grouped: BTreeMap<(String, String), Vec<words::Entry>> = BTreeMap::new();
    for item in items {
        if !languages.all.contains(&item.language) {
            return Err(Error::Index(format!(
                "`{}` is not a language of this project: add it to search.document_languages or search.query_languages",
                item.language
            )));
        }
        if !files.contains(&item.path) {
            return Err(Error::Index(format!(
                "`{}` is not a document that is searched",
                item.path
            )));
        }
        if loaded.insert(item.path.clone()) {
            let (body, first_line, _) = read_body(root, &item.path);
            for s in sections(&body, first_line) {
                current.insert(
                    (item.path.clone(), s.trail.join(" > "), s.part),
                    words::hash(&s.text),
                );
            }
        }
        let wanted = (item.path.clone(), item.section.clone(), item.part);
        match current.get(&wanted) {
            None => {
                return Err(Error::Index(format!(
                    "`{}` has no section `{}` (part {}): list the sections again",
                    item.path, item.section, item.part
                )));
            }
            Some(hash) if *hash != item.hash => {
                return Err(Error::Index(format!(
                    "the text of `{}` > `{}` changed since it was listed: list the sections again",
                    item.path, item.section
                )));
            }
            Some(_) => {}
        }
        grouped
            .entry((item.language.clone(), item.path.clone()))
            .or_default()
            .push(words::Entry {
                section: item.section.clone(),
                part: item.part,
                hash: item.hash.clone(),
                words: words::clean(&item.words),
            });
    }
    let count = grouped.values().map(Vec::len).sum();
    for ((language, path), entries) in grouped {
        words::write(root, &language, &path, entries)?;
    }
    Ok(count)
}

/// Changes when the size or the time of a file changes. Reading every document to hash it
/// would make a search with nothing changed slow.
fn file_signature(path: &Path) -> String {
    let Ok(meta) = fs::metadata(path) else {
        return String::new();
    };
    let nanos = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos());
    format!("file:{}:{nanos}", meta.len())
}

/// Brings the index in line with the graph and the documents beside it, reading only the files
/// that changed. Returns what was done and the new manifest entries.
fn sync(
    root: &Path,
    graph: &Graph,
    index: &Index,
    fields: &Fields,
    languages: &Languages,
    previous: Option<Manifest>,
) -> Result<(SyncStats, BTreeMap<String, String>), Error> {
    let known = previous.map(|m| m.files).unwrap_or_default();
    let mut files = BTreeMap::new();
    let mut stats = SyncStats::default();
    let mut to_index: Vec<(String, Option<&Node>)> = Vec::new();
    let related = words::signatures(root);
    let with_words = |path: &str, sig: String| match related.get(path) {
        Some(w) => format!("{sig}\0{w}"),
        None => sig,
    };
    let mut found: Vec<(String, String, Option<&Node>)> = graph
        .nodes
        .iter()
        .map(|n| (key(n), with_words(&key(n), signature(n)), Some(n)))
        .collect();
    for (full, path) in documents(root, graph) {
        let sig = with_words(&path, file_signature(&full));
        found.push((path, sig, None));
    }
    for (path, sig, node) in found {
        if files.contains_key(&path) {
            continue;
        }
        match known.get(&path) {
            Some(old) if *old == sig => stats.unchanged += 1,
            Some(_) => {
                stats.updated += 1;
                to_index.push((path.clone(), node));
            }
            None => {
                stats.added += 1;
                to_index.push((path.clone(), node));
            }
        }
        files.insert(path, sig);
    }
    let gone: Vec<&String> = known.keys().filter(|p| !files.contains_key(*p)).collect();
    stats.removed = gone.len();

    if !to_index.is_empty() || !gone.is_empty() {
        let mut writer: IndexWriter = index.writer_with_num_threads(1, WRITER_MEMORY)?;
        for path in gone {
            writer.delete_term(Term::from_field_text(fields.path, path));
        }
        for (path, node) in to_index {
            add(&writer, fields, languages, root, &path, node)?;
        }
        writer.commit()?;
        writer.wait_merging_threads()?;
    }
    Ok((stats, files))
}

/// An open index that matches one memoized graph. While the graph is the
/// same, a search needs no lock, no sync and no reopening of the files.
struct Live {
    root: PathBuf,
    graph: Arc<OnceLock<Vec<Finding>>>,
    index: Index,
    reader: IndexReader,
    fields: Fields,
}

static LIVE: Mutex<Option<Live>> = Mutex::new(None);

fn live_lock() -> std::sync::MutexGuard<'static, Option<Live>> {
    LIVE.lock().unwrap_or_else(|e| e.into_inner())
}

// spec: REQ-SEARCH-0001
// spec: REQ-SEARCH-0002
// spec: REQ-SEARCH-0005
// spec: REQ-SEARCH-0006
// spec: REQ-SEARCH-0007
// spec: REQ-SEARCH-0008
/// Searches the nodes of `graph`. With `persist` the index is kept under
/// `.oxispec/cache/search` and updated in place, otherwise it is built in
/// memory for this one search. `rebuild` throws a stored index away first.
pub fn search(
    root: &Path,
    graph: &Graph,
    persist: bool,
    rebuild: bool,
    query: &SearchQuery,
) -> Result<(Vec<Hit>, SyncStats), Error> {
    if persist && !rebuild && crate::index::keeps_graph() {
        let live = live_lock();
        if let Some(l) = live.as_ref()
            && l.root == root
            && Arc::ptr_eq(&l.graph, &graph.checked)
        {
            let hits = run(&l.index, &l.reader, &l.fields, query)?;
            return Ok((hits, SyncStats::default()));
        }
    }
    let languages = Languages::of_project(root);
    let (schema, fields) = schema(&languages);
    let dir = root.join(SEARCH_DIR);
    // Two processes must not build or update the stored index at once: one would
    // delete the files the other is writing. The lock is released when `_lock` is dropped.
    let _lock = if persist {
        fs::create_dir_all(root.join(crate::index::CACHE_DIR))?;
        let file = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(root.join(crate::index::CACHE_DIR).join("search.lock"))?;
        file.lock()?;
        Some(file)
    } else {
        None
    };
    let (index, previous) = if persist {
        open(&dir, &schema, &languages, rebuild)?
    } else {
        let index = Index::create_in_ram(schema);
        language::register(&index, &languages.all);
        (index, None)
    };
    let (stats, files) = sync(root, graph, &index, &fields, &languages, previous)?;
    if persist && (stats.changed() > 0 || !dir.join(MANIFEST).exists()) {
        write_manifest(&dir, &Manifest::current(files, &languages.signature))?;
    }
    let reader = index.reader()?;
    let hits = run(&index, &reader, &fields, query)?;
    if persist && crate::index::keeps_graph() {
        *live_lock() = Some(Live {
            root: root.to_path_buf(),
            graph: graph.checked.clone(),
            index,
            reader,
            fields,
        });
    }
    Ok((hits, stats))
}

fn text(document: &TantivyDocument, field: Field) -> Option<String> {
    document
        .get_first(field)
        .and_then(|v| v.as_str())
        .map(str::to_string)
}

/// The nodes that have every word of the query, then, when there are fewer than the limit, the
/// nodes that have some of them, marked as partial.
fn run(
    index: &Index,
    reader: &IndexReader,
    fields: &Fields,
    query: &SearchQuery,
) -> Result<Vec<Hit>, Error> {
    let limit = query.limit.max(1);
    let mut hits = find(index, reader, fields, query, true, limit)?;
    if hits.len() < limit {
        let have: std::collections::HashSet<PathBuf> =
            hits.iter().map(|h| h.path.clone()).collect();
        let loose = find(index, reader, fields, query, false, limit + hits.len())?;
        for mut hit in loose {
            if hits.len() >= limit {
                break;
            }
            if !have.contains(&hit.path) {
                hit.partial = true;
                hits.push(hit);
            }
        }
    }
    Ok(hits)
}

fn find(
    index: &Index,
    reader: &IndexReader,
    fields: &Fields,
    query: &SearchQuery,
    every_word: bool,
    limit: usize,
) -> Result<Vec<Hit>, Error> {
    let searcher = reader.searcher();
    let mut searched = vec![
        fields.ids,
        fields.head_raw,
        fields.body_raw,
        fields.head_pairs,
        fields.body_pairs,
        fields.parts,
    ];
    for s in &fields.stems {
        searched.push(s.head);
        searched.push(s.body);
    }
    searched.extend(fields.related.iter().map(|(_, f)| *f));
    let mut parser = QueryParser::for_index(index, searched);
    if every_word {
        parser.set_conjunction_by_default();
    }
    parser.set_field_boost(fields.ids, 4.0);
    parser.set_field_boost(fields.head_raw, 3.0);
    parser.set_field_boost(fields.head_pairs, 3.0);
    for s in &fields.stems {
        parser.set_field_boost(s.head, 3.0);
    }
    // Words an agent wrote count less than the text itself.
    for (_, field) in &fields.related {
        parser.set_field_boost(*field, 0.5);
    }
    // A query with a stray quote or colon is still a query: search for what parses.
    let (mut parsed, _problems) = parser.parse_query_lenient(&query.text);
    if !every_word && let Some(pairs) = pairs_in_common(index, fields, &query.text) {
        parsed = Box::new(BooleanQuery::new(vec![
            (Occur::Should, parsed),
            (Occur::Should, pairs),
        ]));
    }

    let mut clauses: Vec<(Occur, Box<dyn Query>)> = vec![(Occur::Must, parsed)];
    if !query.types.is_empty() {
        let any_type: Vec<(Occur, Box<dyn Query>)> = query
            .types
            .iter()
            .map(|ty| {
                let term = Term::from_field_text(fields.ty, ty);
                let query: Box<dyn Query> =
                    Box::new(TermQuery::new(term, IndexRecordOption::Basic));
                (Occur::Should, query)
            })
            .collect();
        clauses.push((Occur::Must, Box::new(BooleanQuery::new(any_type))));
    }
    if let Some(value) = &query.status {
        let term = Term::from_field_text(fields.status, value);
        clauses.push((
            Occur::Must,
            Box::new(TermQuery::new(term, IndexRecordOption::Basic)),
        ));
    }
    let combined = BooleanQuery::new(clauses);
    // The text is stored once, as written. The words that matched may be the words as written, their
    // stems, or pairs of characters, so there is a generator for each and the one with most
    // matches is shown.
    let mut snippets = vec![SnippetGenerator::create(
        &searcher,
        &combined,
        fields.body_raw,
    )?];
    snippets.push(SnippetGenerator::create(
        &searcher,
        &combined,
        fields.body_pairs,
    )?);
    for s in &fields.stems {
        snippets.push(SnippetGenerator::create(&searcher, &combined, s.body)?);
    }

    // A file has a section for each heading and a result is the best section of a file, so the
    // sections are read in order of score until `limit` different files are found.
    let mut window = (limit * 8).max(40);
    loop {
        let found = searcher.search(&combined, &TopDocs::with_limit(window).order_by_score())?;
        let exhausted = found.len() < window;
        let mut seen = std::collections::HashSet::new();
        let mut hits = Vec::with_capacity(limit);
        for (score, address) in found {
            let document: TantivyDocument = searcher.doc(address)?;
            let path = text(&document, fields.path).unwrap_or_default();
            if !seen.insert(path.clone()) {
                continue;
            }
            let stored = text(&document, fields.body_raw).unwrap_or_default();
            let snippet = snippets
                .iter()
                .map(|g| g.snippet(&stored))
                .max_by_key(|s| s.highlighted().len());
            let snippet = snippet
                .filter(|s| !s.fragment().is_empty())
                .map(|s| highlight(&s));
            hits.push(Hit {
                id: text(&document, fields.id),
                ty: text(&document, fields.ty),
                status: text(&document, fields.status),
                title: text(&document, fields.title),
                path: PathBuf::from(path),
                section: text(&document, fields.section),
                line: document
                    .get_first(fields.line)
                    .and_then(|v| v.as_u64())
                    .map(|n| n as usize),
                score,
                snippet,
                partial: false,
                semantic: false,
            });
            if hits.len() >= limit {
                break;
            }
        }
        if hits.len() >= limit || exhausted || window >= 50_000 {
            return Ok(hits);
        }
        window *= 4;
    }
}

/// A sentence in a script written without spaces is one run of characters, so it is one phrase of
/// pairs and finds only the text that says it the same way. This is the query for text that has
/// at least half of its pairs, wherever they are.
fn pairs_in_common(index: &Index, fields: &Fields, text: &str) -> Option<Box<dyn Query>> {
    if !language::has_pairs(text) {
        return None;
    }
    let mut analyzer = index.tokenizers().get(language::PAIRS)?;
    let mut stream = analyzer.token_stream(text);
    let mut pairs: Vec<String> = Vec::new();
    while stream.advance() {
        let token = &stream.token().text;
        if language::has_pairs(token) && !pairs.contains(token) {
            pairs.push(token.clone());
        }
    }
    if pairs.len() < 3 {
        return None;
    }
    let mut each: Vec<Box<dyn Query>> = Vec::new();
    for pair in &pairs {
        let in_either: Vec<(Occur, Box<dyn Query>)> = [fields.head_pairs, fields.body_pairs]
            .iter()
            .map(|f| {
                let term = Term::from_field_text(*f, pair);
                let q: Box<dyn Query> =
                    Box::new(TermQuery::new(term, IndexRecordOption::WithFreqs));
                (Occur::Should, q)
            })
            .collect();
        each.push(Box::new(BooleanQuery::new(in_either)));
    }
    let needed = pairs.len().div_ceil(2).max(2);
    Some(Box::new(BooleanQuery::with_minimum_required_clauses(
        each.into_iter().map(|q| (Occur::Should, q)).collect(),
        needed,
    )))
}

/// The text of the document between matches. Bold in the document is shown plain, so that `**`
/// in a snippet marks a matched word and nothing else.
fn plain(text: &str) -> String {
    text.replace("**", "")
}

/// The fragment on one line, with the matched words in `**`.
fn highlight(snippet: &tantivy::snippet::Snippet) -> String {
    let fragment = snippet.fragment();
    let mut out = String::new();
    let mut from = 0;
    // Overlapping pairs of characters give overlapping ranges: show them as one.
    let mut ranges: Vec<std::ops::Range<usize>> = snippet.highlighted().to_vec();
    ranges.sort_by_key(|r| r.start);
    let mut merged: Vec<std::ops::Range<usize>> = Vec::new();
    for range in ranges {
        match merged.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => merged.push(range),
        }
    }
    for range in merged {
        out.push_str(&plain(&fragment[from..range.start]));
        out.push_str("**");
        out.push_str(&fragment[range.clone()]);
        out.push_str("**");
        from = range.end;
    }
    out.push_str(&plain(&fragment[from..]));
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, name: &str, text: &str) {
        let path = root.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn requirement(id: &str, status: &str, name: &str, text: &str) -> String {
        format!(
            "---\nid: {id}\ntype: requirement\nstatus: {status}\n---\n### Requirement: {name}\n{text}\n\n#### Scenario: S {{#S1}}\n- **WHEN** a\n- **THEN** b\n"
        )
    }

    fn query(text: &str) -> SearchQuery {
        SearchQuery {
            text: text.to_string(),
            types: Vec::new(),
            status: None,
            limit: 10,
        }
    }

    fn ids(hits: &[Hit]) -> Vec<&str> {
        hits.iter().map(|h| h.id.as_deref().unwrap_or("")).collect()
    }

    fn project() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write(
            root,
            "specs/a.md",
            &requirement(
                "REQ-A-0001",
                "draft",
                "Session timeout",
                "The system SHALL end an idle administrator session.",
            ),
        );
        write(
            root,
            "specs/b.md",
            &requirement(
                "REQ-A-0002",
                "accepted",
                "Password length",
                "The system SHALL reject short passwords.",
            ),
        );
        write(
            root,
            "specs/adr/0001.md",
            "---\nid: ADR-0001\ntype: adr\n---\n# ADR-0001: Use Postgres\n\nThe system stores sessions in Postgres.\n",
        );
        dir
    }

    // verifies: REQ-SEARCH-0002.S3
    #[test]
    fn searches_at_the_same_time_share_one_index_without_errors() {
        let dir = project();
        let root = dir.path().to_path_buf();
        let graph = std::sync::Arc::new(crate::graph::Graph::load(&root));
        let handles: Vec<_> = (0..8)
            .map(|_| {
                let (root, graph) = (root.clone(), graph.clone());
                std::thread::spawn(move || search(&root, &graph, true, false, &query("session")))
            })
            .collect();
        for h in handles {
            let (hits, _) = h.join().unwrap().expect("a search that does not fail");
            assert!(!hits.is_empty());
        }
    }

    // verifies: REQ-SEARCH-0001.S1
    #[test]
    fn finds_words_in_the_text_the_title_and_the_id() {
        let dir = project();
        let graph = Graph::load(dir.path());
        let ask = |text: &str| {
            search(dir.path(), &graph, false, false, &query(text))
                .unwrap()
                .0
        };

        assert_eq!(ids(&ask("idle administrator")), ["REQ-A-0001"]);
        assert_eq!(ids(&ask("postgres")), ["ADR-0001"]);
        assert_eq!(ids(&ask("REQ-A-0002")), ["REQ-A-0002"]);
        assert!(ask("nonexistentword").is_empty());
        // A stray quote does not break the query.
        assert_eq!(ids(&ask("\"session")), ["REQ-A-0001", "ADR-0001"]);
    }

    // verifies: REQ-SEARCH-0001.S2
    #[test]
    fn a_title_match_ranks_above_a_text_match() {
        let dir = project();
        let graph = Graph::load(dir.path());
        let (hits, _) = search(dir.path(), &graph, false, false, &query("session")).unwrap();
        assert_eq!(ids(&hits), ["REQ-A-0001", "ADR-0001"]);
        assert!(hits[0].score > hits[1].score);
        assert_eq!(
            hits[0].title.as_deref(),
            Some("Session timeout"),
            "a requirement has no # heading, so its name is shown"
        );
        assert_eq!(hits[1].title.as_deref(), Some("Use Postgres"));
    }

    // verifies: REQ-SEARCH-0001.S5
    #[test]
    fn nodes_with_some_of_the_words_follow_those_with_all_marked_partial() {
        let dir = project();
        let graph = Graph::load(dir.path());
        let ask = |text: &str, limit: usize| {
            let q = SearchQuery {
                limit,
                ..query(text)
            };
            search(dir.path(), &graph, false, false, &q).unwrap().0
        };
        let hits = ask("idle passwords", 10);
        assert_eq!(ids(&hits).len(), 2, "each has one of the two words");
        assert!(hits.iter().all(|h| h.partial));
        // One node has both words: it comes first and is not partial.
        let hits = ask("system postgres sessions", 10);
        assert_eq!(hits[0].id.as_deref(), Some("ADR-0001"));
        assert!(!hits[0].partial);
        assert!(hits[1..].iter().all(|h| h.partial));
        // The limit counts both kinds, and a word that is nowhere finds nothing.
        assert_eq!(ask("system postgres sessions", 2).len(), 2);
        assert!(ask("nonexistentword anotherone", 10).is_empty());
        // One word that matches is never partial.
        assert!(ask("postgres", 10).iter().all(|h| !h.partial));
    }

    // verifies: REQ-SEARCH-0001.S6
    #[test]
    fn a_title_in_the_frontmatter_and_the_name_of_a_requirement_are_searched() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write(
            root,
            "specs/a.md",
            "---\nid: ADR-0009\ntype: adr\ntitle: Lighthouse maintenance schedule\n---\n# ADR-0009: Record\n\nNothing about it is written here.\n",
        );
        write(
            root,
            "specs/b.md",
            &requirement(
                "REQ-B-0001",
                "draft",
                "Refund window",
                "The system SHALL end it.",
            ),
        );
        let graph = Graph::load(root);
        let ask = |text: &str| search(root, &graph, false, false, &query(text)).unwrap().0;
        let hits = ask("lighthouse maintenance");
        assert_eq!(ids(&hits), ["ADR-0009"]);
        assert!(!hits[0].partial);
        assert_eq!(
            hits[0].title.as_deref(),
            Some("Record"),
            "the heading is shown"
        );
        assert_eq!(ids(&ask("refund window")), ["REQ-B-0001"]);
        assert!(ask("refund window")[0].score > 0.0);
    }

    // verifies: REQ-SEARCH-0001.S6
    #[test]
    fn a_change_of_the_title_alone_is_indexed_again() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let page = |title: &str| {
            format!("---\nid: ADR-0011\ntype: adr\ntitle: {title}\n---\n# Record\n\nSame text.\n")
        };
        write(root, "specs/a.md", &page("Harbour crane"));
        let ask = |text: &str| {
            let graph = Graph::load(root);
            search(root, &graph, true, false, &query(text)).unwrap()
        };
        assert_eq!(ids(&ask("harbour").0), ["ADR-0011"]);
        write(root, "specs/a.md", &page("Lighthouse"));
        let (hits, stats) = ask("lighthouse");
        assert_eq!(stats.updated, 1, "only the front matter changed");
        assert_eq!(ids(&hits), ["ADR-0011"]);
        assert!(ask("harbour").0.is_empty(), "the old title is gone");
    }

    // verifies: REQ-SEARCH-0001.S7
    #[test]
    fn a_name_with_digits_is_split_at_them() {
        assert_eq!(name_parts("utf8Decoder").trim(), "utf 8 Decoder");
        assert_eq!(name_parts("parseV2Header").trim(), "parse V 2 Header");
        assert_eq!(name_parts("HTTPServer").trim(), "HTTP Server");
        assert_eq!(name_parts("plain words only").trim(), "");
        assert_eq!(
            name_parts("snake_case_name").trim(),
            "",
            "split by the tokenizer"
        );
    }

    // verifies: REQ-SEARCH-0001.S7
    #[test]
    fn a_name_from_code_is_found_whole_and_by_its_parts() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write(
            root,
            "specs/a.md",
            "---\nid: ADR-0010\ntype: adr\n---\n# Record\n\nCall `refundPayment` after `HTTPServer` starts, or `get_user_name`.\n",
        );
        let graph = Graph::load(root);
        let found = |text: &str| {
            let hits = search(root, &graph, false, false, &query(text)).unwrap().0;
            hits.iter()
                .any(|h| h.id.as_deref() == Some("ADR-0010") && !h.partial)
        };
        for text in [
            "refundPayment",
            "refund payment",
            "refund",
            "http server",
            "get user name",
        ] {
            assert!(found(text), "{text}");
        }
    }

    // verifies: REQ-SEARCH-0005.S1
    #[test]
    fn a_document_is_cut_into_sections_at_its_headings() {
        let text = "Before any heading.\n\n# Title\nIntro.\n\n## Part one\nOne.\n\n```\n# not a heading\n```\n\n### Deep\nDeeper.\n\n## Part two\nTwo.\n";
        let all = sections(text, 5);
        let seen: Vec<(String, usize)> =
            all.iter().map(|s| (s.trail.join(" > "), s.line)).collect();
        assert_eq!(
            seen,
            [
                ("".to_string(), 5),
                ("Title".to_string(), 7),
                ("Title > Part one".to_string(), 10),
                ("Title > Part one > Deep".to_string(), 17),
                ("Title > Part two".to_string(), 20),
            ]
        );
        assert!(all[2].text.contains("# not a heading"), "a fence is text");
        // A long section is cut at blank lines, and each part knows its line.
        let long = format!("# T\n{}", "word word word.\n\n".repeat(400));
        let parts = sections(&long, 1);
        assert!(parts.len() > 2, "{}", parts.len());
        assert!(parts.iter().all(|p| p.text.len() <= CHUNK + 20));
        assert!(parts[1].line > parts[0].line);
    }

    // verifies: REQ-SEARCH-0001.S3
    #[test]
    fn bold_in_the_text_is_not_taken_for_a_matched_word() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write(
            root,
            "specs/b.md",
            &requirement(
                "REQ-B-0001",
                "draft",
                "Cranes",
                "The system SHALL **strongly** reject any crane that is not inspected.",
            ),
        );
        let graph = Graph::load(root);
        let (hits, _) = search(root, &graph, false, false, &query("crane")).unwrap();
        let snippet = hits[0].snippet.as_deref().unwrap();
        assert!(snippet.contains("**crane**"), "{snippet}");
        assert!(snippet.contains("strongly"), "{snippet}");
        assert!(!snippet.contains("**strongly**"), "{snippet}");
        // Every mark is around a matched word, the name of the requirement and the text.
        assert!(
            snippet
                .split("**")
                .skip(1)
                .step_by(2)
                .all(|m| m.starts_with("Crane") || m == "crane"),
            "{snippet}"
        );
    }

    // verifies: REQ-SEARCH-0005.S2
    #[test]
    fn a_document_that_is_not_a_node_is_found_with_its_section_and_line() {
        let dir = project();
        let root = dir.path();
        write(
            root,
            "specs/notes/plain.md",
            "# Harbour notes\n\nGeneral words.\n\n## Cranes\n\nThe harbour crane is inspected every March.\n",
        );
        write(
            root,
            "README.md",
            "# Readme\n\nThe harbour crane is outside the documents.\n",
        );
        let graph = Graph::load(root);
        let (hits, _) = search(root, &graph, false, false, &query("crane inspected")).unwrap();
        assert_eq!(hits.len(), 1, "{hits:?}");
        let hit = &hits[0];
        assert_eq!(hit.id, None);
        assert_eq!(hit.ty, None);
        assert_eq!(hit.path, PathBuf::from("specs/notes/plain.md"));
        assert_eq!(hit.section.as_deref(), Some("Harbour notes > Cranes"));
        assert_eq!(hit.line, Some(5));
        assert_eq!(hit.title.as_deref(), Some("Harbour notes"));
        assert!(hit.snippet.as_deref().unwrap().contains("**crane**"));
        // A type or a status asks for nodes, which a plain document is not.
        let typed = SearchQuery {
            types: vec!["adr".into()],
            ..query("crane")
        };
        assert!(
            search(root, &graph, false, false, &typed)
                .unwrap()
                .0
                .is_empty()
        );
    }

    // verifies: REQ-SEARCH-0005.S3
    #[test]
    fn the_section_of_a_node_is_named_and_a_file_is_one_result() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write(
            root,
            "specs/a.md",
            "---\nid: ADR-0020\ntype: adr\n---\n# ADR-0020: Cache\n\n## Context\nThe cache holds sessions.\n\n## Decision\nSessions go into the cache, and the cache expires sessions.\n",
        );
        let graph = Graph::load(root);
        let (hits, _) = search(root, &graph, false, false, &query("sessions cache")).unwrap();
        assert_eq!(hits.len(), 1, "two sections match, one result per file");
        assert_eq!(hits[0].id.as_deref(), Some("ADR-0020"));
        assert_eq!(
            hits[0].section.as_deref(),
            Some("ADR-0020: Cache > Decision")
        );
        assert_eq!(hits[0].line, Some(10), "counted from the top of the file");
    }

    // verifies: REQ-SEARCH-0005.S4
    #[test]
    fn documents_are_left_out_by_ignore_and_followed_when_they_change() {
        let dir = project();
        let root = dir.path();
        write(
            root,
            ".oxispec/config.yaml",
            "format: 1\nmodules: [core, specs]\ndocs_dir: specs\nignore: ['specs/drafts/**']\n",
        );
        write(root, "specs/notes/a.md", "# A\n\nLighthouse keeper.\n");
        write(root, "specs/drafts/b.md", "# B\n\nLighthouse draft.\n");
        let ask = |text: &str| {
            let graph = Graph::load(root);
            search(root, &graph, true, false, &query(text)).unwrap()
        };
        let (hits, stats) = ask("lighthouse");
        assert_eq!(ids(&hits).len(), 1, "{hits:?}");
        assert_eq!(hits[0].path, PathBuf::from("specs/notes/a.md"));
        assert_eq!(stats.added, 4, "three nodes and one document");
        let (_, stats) = ask("lighthouse");
        assert_eq!(stats.unchanged, 4);
        write(
            root,
            "specs/notes/a.md",
            "# A\n\nThe beacon keeper, a longer line.\n",
        );
        let (hits, stats) = ask("beacon");
        assert_eq!(stats.updated, 1);
        assert_eq!(hits.len(), 1);
        assert!(ask("lighthouse").0.is_empty(), "the old text is gone");
        fs::remove_file(root.join("specs/notes/a.md")).unwrap();
        let (hits, stats) = ask("beacon");
        assert_eq!(stats.removed, 1);
        assert!(hits.is_empty());
    }

    // verifies: REQ-SEARCH-0001.S3
    #[test]
    fn snippets_mark_the_matched_words() {
        let dir = project();
        let graph = Graph::load(dir.path());
        let (hits, _) = search(dir.path(), &graph, false, false, &query("passwords")).unwrap();
        let snippet = hits[0].snippet.as_deref().unwrap();
        assert!(snippet.contains("reject short **passwords**"), "{snippet}");
        assert!(!snippet.contains('\n'));
    }

    // verifies: REQ-SEARCH-0001.S4
    #[test]
    fn type_and_status_narrow_the_results() {
        let dir = project();
        let graph = Graph::load(dir.path());
        let ask = |ty: Option<&str>, status: Option<&str>| {
            let q = SearchQuery {
                types: ty.map(String::from).into_iter().collect(),
                status: status.map(String::from),
                ..query("system")
            };
            search(dir.path(), &graph, false, false, &q).unwrap().0
        };
        assert_eq!(ids(&ask(None, None)).len(), 3);
        assert_eq!(ids(&ask(Some("adr"), None)), ["ADR-0001"]);
        assert_eq!(ids(&ask(None, Some("accepted"))), ["REQ-A-0002"]);
        assert!(ask(Some("adr"), Some("accepted")).is_empty());
    }

    // verifies: REQ-SEARCH-0002.S1
    #[test]
    fn a_stored_index_only_redoes_what_changed() {
        let dir = project();
        let root = dir.path();
        let ask = |text: &str| {
            let graph = Graph::load(root);
            search(root, &graph, true, false, &query(text)).unwrap()
        };

        let (hits, stats) = ask("session");
        assert_eq!(hits.len(), 2);
        assert_eq!(
            stats,
            SyncStats {
                added: 3,
                updated: 0,
                removed: 0,
                unchanged: 0
            }
        );
        assert!(root.join(SEARCH_DIR).join(MANIFEST).is_file());

        let (_, stats) = ask("session");
        assert_eq!(
            stats,
            SyncStats {
                added: 0,
                updated: 0,
                removed: 0,
                unchanged: 3
            }
        );

        // Edit one file, delete one, add one.
        write(
            root,
            "specs/a.md",
            &requirement(
                "REQ-A-0001",
                "draft",
                "Session timeout",
                "The system SHALL lock the screen of an idle operator.",
            ),
        );
        fs::remove_file(root.join("specs/b.md")).unwrap();
        write(
            root,
            "specs/c.md",
            &requirement(
                "REQ-A-0003",
                "draft",
                "Audit log",
                "The system SHALL record every login.",
            ),
        );
        let (hits, stats) = ask("idle");
        assert_eq!(
            stats,
            SyncStats {
                added: 1,
                updated: 1,
                removed: 1,
                unchanged: 1
            }
        );
        assert_eq!(ids(&hits), ["REQ-A-0001"]);
        assert!(hits[0].snippet.as_deref().unwrap().contains("**idle**"));
        assert!(ask("administrator").0.is_empty(), "the old text is gone");
        assert!(ask("passwords").0.is_empty(), "the deleted file is gone");
        assert_eq!(ids(&ask("login").0), ["REQ-A-0003"]);

        // A changed status alone is picked up too.
        write(
            root,
            "specs/c.md",
            &requirement(
                "REQ-A-0003",
                "accepted",
                "Audit log",
                "The system SHALL record every login.",
            ),
        );
        let graph = Graph::load(root);
        let q = SearchQuery {
            status: Some("accepted".into()),
            ..query("login")
        };
        let (hits, stats) = search(root, &graph, true, false, &q).unwrap();
        assert_eq!(stats.updated, 1);
        assert_eq!(ids(&hits), ["REQ-A-0003"]);
    }

    // verifies: REQ-SEARCH-0002.S2
    #[test]
    fn a_damaged_or_old_index_is_rebuilt() {
        let dir = project();
        let root = dir.path();
        let graph = Graph::load(root);
        search(root, &graph, true, false, &query("session")).unwrap();

        fs::write(root.join(SEARCH_DIR).join(MANIFEST), "not json").unwrap();
        let (hits, stats) = search(root, &graph, true, false, &query("session")).unwrap();
        assert_eq!(hits.len(), 2);
        assert_eq!(stats.added, 3);

        let (_, stats) = search(root, &graph, true, true, &query("session")).unwrap();
        assert_eq!(stats.added, 3, "--rebuild starts again");

        // Without a stored index, nothing is left behind.
        let other = project();
        let graph = Graph::load(other.path());
        search(other.path(), &graph, false, false, &query("session")).unwrap();
        assert!(!other.path().join(SEARCH_DIR).exists());
    }

    fn with_languages(root: &Path, yaml: &str) {
        write(
            root,
            ".oxispec/config.yaml",
            &format!("modules: [core]\n{yaml}"),
        );
    }

    // verifies: REQ-SEARCH-0006.S1
    #[test]
    fn words_are_matched_by_the_stems_of_the_language_of_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        with_languages(
            root,
            "search:\n  document_languages: [en, de]\n  paths:\n    specs/de/**: de\n",
        );
        write(
            root,
            "specs/de/a.md",
            "# Zahlung\n\nDie Rückerstattungen werden geprüft.\n",
        );
        write(root, "specs/b.md", "# Payment\n\nRefunds are checked.\n");
        let ask = |text: &str| {
            let graph = Graph::load(root);
            search(root, &graph, true, false, &query(text)).unwrap().0
        };
        let hits = ask("Rückerstattung");
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert_eq!(hits[0].path, PathBuf::from("specs/de/a.md"));
        assert!(!hits[0].partial);
        let hits = ask("refund");
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert_eq!(hits[0].path, PathBuf::from("specs/b.md"));
    }

    // verifies: REQ-SEARCH-0006.S2
    #[test]
    fn text_without_spaces_is_matched_by_pairs_of_characters() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        with_languages(
            root,
            "search:\n  document_languages: [en, ja]\n  paths:\n    specs/ja/**: ja\n",
        );
        write(
            root,
            "specs/ja/a.md",
            "# 返金\n\n返金は五営業日以内に行います。\n",
        );
        write(root, "specs/b.md", "# Other\n\nNothing here.\n");
        let graph = Graph::load(root);
        let (hits, _) = search(root, &graph, true, false, &query("営業日")).unwrap();
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert!(
            hits[0].snippet.as_deref().unwrap().contains("**"),
            "{hits:?}"
        );
        let (hits, _) = search(root, &graph, true, false, &query("セッション")).unwrap();
        assert!(hits.is_empty(), "{hits:?}");
    }

    // verifies: REQ-SEARCH-0006.S3
    // verifies: REQ-SEARCH-0006.S4
    #[test]
    fn the_language_of_a_file_comes_from_its_frontmatter_then_its_path() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        with_languages(
            root,
            "search:\n  document_languages: [en, de]\n  paths:\n    specs/de/**: de\n",
        );
        write(root, "specs/de/a.md", "# A\n\nDie Zahlungen laufen.\n");
        write(
            root,
            "specs/b.md",
            "---\nlanguage: de\n---\n# B\n\nDie Zahlungen laufen.\n",
        );
        write(root, "specs/c.md", "# C\n\nDie Zahlungen laufen.\n");
        write(
            root,
            "specs/d.md",
            "---\nlanguage: fr\n---\n# D\n\nDie Zahlungen laufen.\n",
        );
        let graph = Graph::load(root);
        let (hits, _) = search(root, &graph, true, false, &query("Zahlung")).unwrap();
        let mut found: Vec<String> = hits.iter().map(|h| h.path.display().to_string()).collect();
        found.sort();
        assert_eq!(found, ["specs/b.md", "specs/de/a.md"], "{hits:?}");
        let (hits, _) = search(root, &graph, true, false, &query("Zahlungen")).unwrap();
        assert_eq!(
            hits.len(),
            4,
            "as written, the word is found in every file: {hits:?}"
        );
    }

    // verifies: REQ-SEARCH-0006.S5
    #[test]
    fn the_index_is_made_again_when_the_languages_change() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write(
            root,
            "specs/a.md",
            "# A\n\nDie Rückerstattungen werden geprüft.\n",
        );
        let ask = |text: &str| {
            let graph = Graph::load(root);
            search(root, &graph, true, false, &query(text)).unwrap()
        };
        assert!(ask("Rückerstattung").0.is_empty());
        with_languages(root, "search:\n  document_languages: [de]\n");
        let (hits, stats) = ask("Rückerstattung");
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert_eq!(stats.added, 1, "everything was read again");
    }

    fn write_words(
        root: &Path,
        language: &str,
        path: &str,
        section: &str,
        hash: &str,
        words: &[&str],
    ) {
        let items = [NewWords {
            path: path.into(),
            language: language.into(),
            section: section.into(),
            part: 0,
            hash: hash.into(),
            words: words.iter().map(|w| w.to_string()).collect(),
        }];
        let graph = Graph::load(root);
        words_add(root, &graph, &items).unwrap();
    }

    fn wanted(root: &Path, language: &str) -> Vec<WordsWanted> {
        let graph = Graph::load(root);
        words_scan(root, &graph)
            .into_iter()
            .filter(|w| w.language == language)
            .collect()
    }

    // verifies: REQ-SEARCH-0007.S1
    // verifies: REQ-SEARCH-0007.S2
    #[test]
    fn a_query_in_another_language_finds_the_section_by_the_words_an_agent_wrote() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        with_languages(root, "search:\n  document_languages: [de, en]\n");
        write(
            root,
            "specs/a.md",
            "---\nlanguage: de\n---\n# Zahlung\n\nDie Erstattung dauert fünf Tage.\n",
        );
        write(
            root,
            "specs/b.md",
            "---\nlanguage: en\n---\n# Refund\n\nA refund takes five days.\n",
        );
        let ask = |text: &str| {
            let graph = Graph::load(root);
            search(root, &graph, true, false, &query(text)).unwrap().0
        };
        let before = ask("reimbursement");
        assert!(before.is_empty(), "{before:?}");
        let list = wanted(root, "en");
        assert_eq!(list.len(), 2, "{list:?}");
        assert!(list.iter().all(|w| w.state == "missing"));
        let a = list.iter().find(|w| w.path == "specs/a.md").unwrap();
        assert_eq!(
            (a.section.as_str(), a.section_language.as_str()),
            ("Zahlung", "de")
        );
        write_words(
            root,
            "en",
            "specs/a.md",
            "Zahlung",
            &a.hash,
            &["reimbursement", "money back"],
        );
        let hits = ask("reimbursement");
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert_eq!(hits[0].path, PathBuf::from("specs/a.md"));
        assert!(
            hits[0].snippet.is_none(),
            "the words are not the text: {hits:?}"
        );
        let hits = ask("refund");
        assert_eq!(
            hits[0].path,
            PathBuf::from("specs/b.md"),
            "the text ranks first: {hits:?}"
        );
        assert!(wanted(root, "en").iter().any(|w| w.state == "current"));
    }

    // verifies: REQ-SEARCH-0007.S3
    // verifies: REQ-SEARCH-0007.S6
    #[test]
    fn old_words_are_listed_as_old_and_still_used() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        with_languages(root, "search:\n  document_languages: [de, en]\n");
        write(
            root,
            "specs/a.md",
            "---\nlanguage: de\n---\n# Zahlung\n\nDie Erstattung dauert fünf Tage.\n",
        );
        let hash = wanted(root, "en")[0].hash.clone();
        write_words(
            root,
            "en",
            "specs/a.md",
            "Zahlung",
            &hash,
            &["reimbursement"],
        );
        let ask = |text: &str| {
            let graph = Graph::load(root);
            search(root, &graph, true, false, &query(text)).unwrap()
        };
        assert_eq!(ask("reimbursement").0.len(), 1);
        let (_, stats) = ask("reimbursement");
        assert_eq!(stats.unchanged, 1);
        write(
            root,
            "specs/a.md",
            "---\nlanguage: de\n---\n# Zahlung\n\nDie Erstattung dauert nun zehn Tage.\n",
        );
        assert_eq!(wanted(root, "en")[0].state, "old");
        assert_eq!(ask("reimbursement").0.len(), 1, "old words are still used");
        let new_hash = wanted(root, "en")[0].hash.clone();
        write_words(
            root,
            "en",
            "specs/a.md",
            "Zahlung",
            &new_hash,
            &["repayment"],
        );
        let (hits, stats) = ask("repayment");
        assert_eq!(hits.len(), 1);
        assert_eq!(stats.updated, 1, "only the document the words are for");
        assert!(ask("reimbursement").0.is_empty(), "the words were replaced");
    }

    // verifies: REQ-SEARCH-0007.S4
    #[test]
    fn words_for_something_that_is_not_there_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write(root, "specs/a.md", "# A\n\nText.\n");
        let graph = Graph::load(root);
        let hash = words_scan(root, &graph)[0].hash.clone();
        let item = |path: &str, language: &str, section: &str, hash: &str| NewWords {
            path: path.into(),
            language: language.into(),
            section: section.into(),
            part: 0,
            hash: hash.into(),
            words: vec!["w".into()],
        };
        let good = item("specs/a.md", "en", "A", &hash);
        for bad in [
            item("specs/a.md", "fr", "A", &hash),
            item("specs/zzz.md", "en", "A", &hash),
            item("specs/a.md", "en", "B", &hash),
            item("specs/a.md", "en", "A", "0000"),
        ] {
            let err = words_add(root, &graph, &[good.clone(), bad])
                .unwrap_err()
                .to_string();
            assert!(
                err.contains("list") || err.contains("language") || err.contains("searched"),
                "{err}"
            );
        }
        assert!(!root.join(words::DIR).exists(), "nothing was kept");
        assert_eq!(words_add(root, &graph, &[good]).unwrap(), 1);
    }

    // verifies: REQ-SEARCH-0007.S5
    #[test]
    fn a_query_language_has_its_own_stemmer() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        with_languages(
            root,
            "search:\n  document_languages: [en]\n  query_languages: [es]\n",
        );
        write(root, "specs/a.md", "# Refunds\n\nThe money goes back.\n");
        let graph = Graph::load(root);
        let hash = words_scan(root, &graph)[0].hash.clone();
        write_words(root, "es", "specs/a.md", "Refunds", &hash, &["reembolsos"]);
        let (hits, _) = search(root, &graph, true, false, &query("reembolso")).unwrap();
        assert_eq!(hits.len(), 1, "{hits:?}");
    }
}
