//! The languages of the documents: how each is split into words, and which one a file is in.

use std::path::Path;

use tantivy::Index;
use tantivy::tokenizer::{
    Language, LowerCaser, RemoveLongFilter, SimpleTokenizer, Stemmer, TextAnalyzer, Token,
    TokenStream, Tokenizer,
};

use crate::config::SearchConfig;

/// What the engine can do for a language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Words are reduced to their stems.
    Stemmed(Language),
    /// Words are matched whole.
    Words,
    /// Written without spaces: split into overlapping pairs of characters.
    NoSpaces,
}

/// The language by its code: `en`, `de`, `ja`. A code the engine has nothing for is matched by
/// whole words.
pub fn kind(code: &str) -> Kind {
    let stemmer = match code {
        "ar" => Language::Arabic,
        "da" => Language::Danish,
        "nl" => Language::Dutch,
        "en" => Language::English,
        "fi" => Language::Finnish,
        "fr" => Language::French,
        "de" => Language::German,
        "el" => Language::Greek,
        "hu" => Language::Hungarian,
        "it" => Language::Italian,
        "no" => Language::Norwegian,
        "pt" => Language::Portuguese,
        "ro" => Language::Romanian,
        "ru" => Language::Russian,
        "es" => Language::Spanish,
        "sv" => Language::Swedish,
        "ta" => Language::Tamil,
        "tr" => Language::Turkish,
        "ja" | "zh" | "th" => return Kind::NoSpaces,
        _ => return Kind::Words,
    };
    Kind::Stemmed(stemmer)
}

/// The name an analyzer is registered under, for the stems of a language.
pub fn stem_name(code: &str) -> String {
    format!("stem_{code}")
}

/// Not `raw`: tantivy keeps that name for the analyzer of fields that are not split.
pub const RAW: &str = "words";
pub const PAIRS: &str = "pairs";

/// Lowercase words, as written.
fn raw() -> TextAnalyzer {
    TextAnalyzer::builder(SimpleTokenizer::default())
        .filter(RemoveLongFilter::limit(40))
        .filter(LowerCaser)
        .build()
}

/// Registers the analyzers of an index: the raw one, the pairs, and the stems of each language
/// the documents are written in that has a stemmer.
pub fn register(index: &Index, codes: &[String]) {
    let manager = index.tokenizers();
    manager.register(RAW, raw());
    manager.register(
        PAIRS,
        TextAnalyzer::builder(PairTokenizer::default())
            .filter(RemoveLongFilter::limit(40))
            .filter(LowerCaser)
            .build(),
    );
    for code in codes {
        if let Kind::Stemmed(language) = kind(code) {
            manager.register(
                &stem_name(code),
                TextAnalyzer::builder(SimpleTokenizer::default())
                    .filter(RemoveLongFilter::limit(40))
                    .filter(LowerCaser)
                    .filter(Stemmer::new(language))
                    .build(),
            );
        }
    }
}

/// A character of a script written without spaces: kana, ideographs, Thai.
fn no_space_char(c: char) -> bool {
    matches!(c as u32,
        0x3040..=0x30FF | 0x31F0..=0x31FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF
        | 0xF900..=0xFAFF | 0x0E00..=0x0E7F | 0x20000..=0x2FA1F)
}

/// Whether a text has characters of a script written without spaces.
pub fn has_pairs(text: &str) -> bool {
    text.chars().any(no_space_char)
}

/// Words are tokens as they are. A run of characters of a script written without spaces gives a
/// token for each two characters in a row (`セッション` gives `セッ`, `ッシ`, `ショ`, `ョン`), or
/// one token for a single character. A query for a word is then a phrase of its pairs.
#[derive(Clone, Default)]
pub struct PairTokenizer {
    token: Token,
}

pub struct PairStream<'a> {
    text: &'a str,
    /// Byte offsets of the characters, with the end of the text.
    marks: Vec<usize>,
    at: usize,
    position: usize,
    token: &'a mut Token,
}

impl Tokenizer for PairTokenizer {
    type TokenStream<'a> = PairStream<'a>;
    fn token_stream<'a>(&'a mut self, text: &'a str) -> PairStream<'a> {
        self.token.reset();
        let mut marks: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
        marks.push(text.len());
        PairStream {
            text,
            marks,
            at: 0,
            position: 0,
            token: &mut self.token,
        }
    }
}

impl PairStream<'_> {
    fn char_at(&self, i: usize) -> char {
        self.text[self.marks[i]..].chars().next().unwrap_or(' ')
    }

    fn give(&mut self, from: usize, to: usize) {
        self.token.text.clear();
        self.token
            .text
            .push_str(&self.text[self.marks[from]..self.marks[to]]);
        self.token.offset_from = self.marks[from];
        self.token.offset_to = self.marks[to];
        self.token.position = self.position;
        self.position += 1;
    }
}

impl TokenStream for PairStream<'_> {
    fn advance(&mut self) -> bool {
        let chars = self.marks.len() - 1;
        while self.at < chars {
            let c = self.char_at(self.at);
            if no_space_char(c) {
                let next_is_pair = self.at + 1 < chars && no_space_char(self.char_at(self.at + 1));
                let previous_is_pair = self.at > 0 && no_space_char(self.char_at(self.at - 1));
                let from = self.at;
                self.at += 1;
                if next_is_pair {
                    self.give(from, from + 2);
                    return true;
                }
                if !previous_is_pair {
                    self.give(from, from + 1);
                    return true;
                }
                // The last character of a run is already the end of a pair.
                continue;
            }
            if c.is_alphanumeric() {
                let from = self.at;
                while self.at < chars && {
                    let d = self.char_at(self.at);
                    d.is_alphanumeric() && !no_space_char(d)
                } {
                    self.at += 1;
                }
                self.give(from, self.at);
                return true;
            }
            self.at += 1;
        }
        false
    }

    fn token(&self) -> &Token {
        self.token
    }

    fn token_mut(&mut self) -> &mut Token {
        self.token
    }
}

/// The languages a project's documents are in, and which file is in which.
pub struct Languages {
    /// The languages the documents are written in. The first is the default.
    pub codes: Vec<String>,
    /// These and the languages people search in, each once: what a query is read in and what
    /// related words are written in.
    pub all: Vec<String>,
    paths: Vec<(ignore::gitignore::Gitignore, String)>,
    /// Changes when the settings do, so an index made for others is made again.
    pub signature: String,
}

impl Languages {
    pub fn new(config: &SearchConfig) -> Languages {
        let paths = config
            .paths
            .iter()
            .filter_map(|(glob, code)| {
                let mut builder = ignore::gitignore::GitignoreBuilder::new("");
                builder.add_line(None, glob).ok()?;
                Some((builder.build().ok()?, code.clone()))
            })
            .collect();
        let text = format!(
            "{:?}\0{:?}\0{:?}",
            config.document_languages, config.query_languages, config.paths
        );
        let mut all = config.document_languages.clone();
        for code in &config.query_languages {
            if !all.contains(code) {
                all.push(code.clone());
            }
        }
        Languages {
            codes: config.document_languages.clone(),
            all,
            paths,
            signature: blake3::hash(text.as_bytes()).to_hex().to_string(),
        }
    }

    /// The settings of a project, or the default (English) when it has none.
    pub fn of_project(root: &Path) -> Languages {
        Languages::new(
            &crate::config::load(root)
                .map(|c| c.search)
                .unwrap_or_default(),
        )
    }

    /// The language of a file: what its front matter says, else the first `paths` entry that
    /// matches it, else the first language of the documents.
    pub fn of_file(&self, key: &str, front_matter: Option<&str>) -> String {
        if let Some(code) = front_matter.map(str::trim).filter(|c| valid_code(c)) {
            return code.to_string();
        }
        for (matcher, code) in &self.paths {
            if matcher.matched_path_or_any_parents(key, false).is_ignore() {
                return code.clone();
            }
        }
        self.codes
            .first()
            .cloned()
            .unwrap_or_else(|| "en".to_string())
    }
}

fn valid_code(code: &str) -> bool {
    (2..=3).contains(&code.len()) && code.chars().all(|c| c.is_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens(text: &str) -> Vec<(String, usize)> {
        let mut analyzer = TextAnalyzer::builder(PairTokenizer::default()).build();
        let mut stream = analyzer.token_stream(text);
        let mut out = Vec::new();
        while let Some(t) = stream.next() {
            out.push((t.text.clone(), t.position));
        }
        out
    }

    #[test]
    fn a_run_of_characters_without_spaces_gives_overlapping_pairs() {
        let got: Vec<String> = tokens("セッション").into_iter().map(|t| t.0).collect();
        assert_eq!(got, ["セッ", "ッシ", "ショ", "ョン"]);
        let got = tokens("返金は五営業日");
        assert_eq!(got[0], ("返金".to_string(), 0));
        assert_eq!(
            got[1],
            ("金は".to_string(), 1),
            "positions follow each other"
        );
        assert_eq!(tokens("会").len(), 1, "one character stays one token");
    }

    #[test]
    fn words_in_such_text_stay_whole() {
        let got: Vec<String> = tokens("使う refundPayment を呼ぶ")
            .into_iter()
            .map(|t| t.0)
            .collect();
        assert_eq!(got, ["使う", "refundPayment", "を呼", "呼ぶ"]);
        assert!(tokens("   ,, ").is_empty());
    }

    #[test]
    fn the_language_of_a_file_comes_from_its_front_matter_then_its_path_then_the_default() {
        let config = SearchConfig {
            document_languages: vec!["en".into(), "de".into(), "ja".into()],
            query_languages: vec![],
            paths: vec![("docs/de/**".into(), "de".into())],
        };
        let languages = Languages::new(&config);
        assert_eq!(languages.of_file("docs/a.md", None), "en");
        assert_eq!(languages.of_file("docs/de/a.md", None), "de");
        assert_eq!(languages.of_file("docs/de/a.md", Some("ja")), "ja");
        assert_eq!(
            languages.of_file("docs/a.md", Some("English")),
            "en",
            "not a code"
        );
        assert_eq!(kind("de"), Kind::Stemmed(Language::German));
        assert_eq!(kind("pl"), Kind::Words);
        assert_eq!(kind("ja"), Kind::NoSpaces);
    }
}
