//! Related words: translations, synonyms and word forms that an agent writes for a section, kept
//! in the project apart from the documents.
//!
//! `.oxispec/search-words/<language>/<file>.json` holds the words of one document in one
//! language. A section is named by its headings and its number among the sections with the same
//! headings, so words stay with a section when its text changes, and the hash of the text they
//! were written for says that they are old.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::Error;

/// Where the words are, relative to the project root.
pub const DIR: &str = ".oxispec/search-words";

/// The most words for one section in one language, and the longest one.
pub const MAX_WORDS: usize = 40;
pub const MAX_LENGTH: usize = 60;

/// The words written for one section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// The headings that lead to the section, joined by ` > `.
    pub section: String,
    /// Which of the sections with these headings: 0 unless a long section was cut.
    #[serde(default)]
    pub part: usize,
    /// The hash of the text the words were written for.
    pub hash: String,
    pub words: Vec<String>,
}

#[derive(Serialize, Deserialize, Default)]
struct WordsFile {
    path: String,
    sections: Vec<Entry>,
}

/// A short hash of the text of a section.
pub fn hash(text: &str) -> String {
    blake3::hash(text.as_bytes()).to_hex()[..16].to_string()
}

/// The name of the file for a document: `/` and `%` are written so that a name is one file name.
fn file_name(path: &str) -> String {
    let mut out = String::new();
    for c in path.chars() {
        match c {
            '%' => out.push_str("%25"),
            '/' => out.push_str("%2F"),
            c => out.push(c),
        }
    }
    out.push_str(".json");
    out
}

fn path_of(file: &str) -> Option<String> {
    let name = file.strip_suffix(".json")?;
    Some(name.replace("%2F", "/").replace("%25", "%"))
}

fn dir(root: &Path, language: &str) -> PathBuf {
    root.join(DIR).join(language)
}

/// For each document that has words, what changes when its words change: the size and time of
/// each file. Nothing is read.
pub fn signatures(root: &Path) -> HashMap<String, String> {
    let mut out: BTreeMap<String, String> = BTreeMap::new();
    let Ok(languages) = fs::read_dir(root.join(DIR)) else {
        return HashMap::new();
    };
    let mut languages: Vec<_> = languages.flatten().collect();
    languages.sort_by_key(|e| e.file_name());
    for language in languages {
        let code = language.file_name().to_string_lossy().to_string();
        let Ok(files) = fs::read_dir(language.path()) else {
            continue;
        };
        for file in files.flatten() {
            let name = file.file_name().to_string_lossy().to_string();
            let Some(path) = path_of(&name) else { continue };
            let Ok(meta) = file.metadata() else { continue };
            let nanos = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_nanos());
            let entry = out.entry(path).or_default();
            entry.push_str(&format!("{code}:{}:{nanos};", meta.len()));
        }
    }
    out.into_iter().collect()
}

/// The words written for a document, in every language: `(language, entry)`.
pub fn read(root: &Path, path: &str) -> Vec<(String, Entry)> {
    let Ok(languages) = fs::read_dir(root.join(DIR)) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for language in languages.flatten() {
        let code = language.file_name().to_string_lossy().to_string();
        let file = language.path().join(file_name(path));
        let Ok(text) = fs::read_to_string(file) else {
            continue;
        };
        // A damaged file is no words, not a failed search.
        let Ok(parsed) = serde_json::from_str::<WordsFile>(&text) else {
            continue;
        };
        out.extend(parsed.sections.into_iter().map(|e| (code.clone(), e)));
    }
    out
}

/// Cleans what an agent wrote: trimmed, no empty or repeated word, not too many and not too long.
pub fn clean(words: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in words {
        let w = w.split_whitespace().collect::<Vec<_>>().join(" ");
        if w.is_empty() || w.chars().count() > MAX_LENGTH || out.contains(&w) {
            continue;
        }
        out.push(w);
        if out.len() >= MAX_WORDS {
            break;
        }
    }
    out
}

/// Writes the entries of one document in one language, replacing the ones for the same section.
pub fn write(root: &Path, language: &str, path: &str, entries: Vec<Entry>) -> Result<(), Error> {
    let folder = dir(root, language);
    fs::create_dir_all(&folder)?;
    let file = folder.join(file_name(path));
    let mut current: WordsFile = fs::read_to_string(&file)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    current.path = path.to_string();
    for entry in entries {
        current
            .sections
            .retain(|e| !(e.section == entry.section && e.part == entry.part));
        if !entry.words.is_empty() {
            current.sections.push(entry);
        }
    }
    current
        .sections
        .sort_by(|a, b| (&a.section, a.part).cmp(&(&b.section, b.part)));
    if current.sections.is_empty() {
        let _ = fs::remove_file(&file);
        return Ok(());
    }
    let text = serde_json::to_string_pretty(&current).map_err(|e| Error::Index(e.to_string()))?;
    let temp = file.with_extension("json.tmp");
    fs::write(&temp, format!("{text}\n"))?;
    fs::rename(&temp, &file)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_one_file_name_and_comes_back() {
        for path in ["docs/a.md", "docs/100%/b.md", "a__b/c.md"] {
            let name = file_name(path);
            assert!(!name.contains('/'), "{name}");
            assert_eq!(path_of(&name).as_deref(), Some(path));
        }
    }

    #[test]
    fn words_are_cleaned_and_bounded() {
        let words: Vec<String> = ["  refund ", "refund", "", "money  back", &"x".repeat(61)]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(clean(&words), ["refund", "money back"]);
        let many: Vec<String> = (0..100).map(|n| format!("w{n}")).collect();
        assert_eq!(clean(&many).len(), MAX_WORDS);
    }

    #[test]
    fn written_words_replace_those_of_the_same_section_and_are_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let entry = |section: &str, words: &[&str]| Entry {
            section: section.into(),
            part: 0,
            hash: "h".into(),
            words: words.iter().map(|s| s.to_string()).collect(),
        };
        write(dir.path(), "de", "docs/a.md", vec![entry("A", &["eins"])]).unwrap();
        write(
            dir.path(),
            "de",
            "docs/a.md",
            vec![entry("B", &["zwei"]), entry("A", &["drei"])],
        )
        .unwrap();
        let read = read(dir.path(), "docs/a.md");
        assert_eq!(read.len(), 2);
        assert_eq!(read[0].0, "de");
        assert_eq!(read[0].1.words, ["drei"]);
        assert!(signatures(dir.path()).contains_key("docs/a.md"));
        write(
            dir.path(),
            "de",
            "docs/a.md",
            vec![entry("A", &[]), entry("B", &[])],
        )
        .unwrap();
        assert!(read_len(dir.path()) == 0, "no words, no file");
    }

    fn read_len(root: &Path) -> usize {
        super::read(root, "docs/a.md").len()
    }
}
