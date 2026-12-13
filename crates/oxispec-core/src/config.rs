//! Project configuration in `.oxispec/config.yaml`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::formats::CustomProfile;

pub const CONFIG_PATH: &str = ".oxispec/config.yaml";

/// The project format this version reads and writes. See docs/versioning.md.
pub const FORMAT: u32 = 1;

/// The folder for the documents of a project that `oxispec init` creates.
pub const DEFAULT_DOCS_DIR: &str = "oxispec";

/// The folders below `docs_dir` that OxiSpec writes into, by the name `Config::dir` takes.
pub const KIND_DIRS: &[&str] = &[
    "requirements",
    "changes",
    "adr",
    "releases",
    "vocabulary",
    "machines",
    "debt",
    "test-plans",
    "test-cases",
    "test-runs",
    "risks",
    "prd",
    "entities",
    "architecture",
];

/// The folder of a project whose config has no `docs_dir`: the name before the folder could be chosen.
pub const LEGACY_DOCS_DIR: &str = "specs";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}: {1}")]
    Io(PathBuf, std::io::Error),
    #[error("invalid config {0}: {1}")]
    Yaml(PathBuf, String),
    #[error("{0} uses format {1}, but this oxispec supports up to format {2}; upgrade oxispec")]
    FormatTooNew(PathBuf, u32, u32),
}

/// How new node IDs are numbered.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IdScheme {
    /// `REQ-AUTH-0001`, the next free number. Simple, and fine for one branch at a time.
    #[default]
    Sequential,
    /// `REQ-AUTH-7K3F`, a random suffix, so parallel branches do not collide.
    Random,
}

/// Where trace annotations are looked for. By default, every text file that
/// git does not ignore, except markdown.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraceConfig {
    /// Globs of files to leave out, for example `vendor/**`.
    #[serde(default)]
    pub exclude: Vec<String>,
    /// Scan only the files of these languages (see `oxispec languages`).
    /// Empty: every text file.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub languages: Vec<String>,
    /// How the comments of a language without a grammar are read, by name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub comments: BTreeMap<String, CommentSyntax>,
    /// Regular expressions for IDs that a test names in its title, for
    /// example `TC-[A-Z]+-\d+` for `it('TC-CAT-001 lists programs', ...)`.
    /// A match counts as `verifies` when a node has that ID.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub test_ids: Vec<String>,
    /// The patterns of `ids:`, copied here when the config is read, so that
    /// an annotation may name an ID of one segment (`// spec: T06`).
    #[serde(skip)]
    pub id_patterns: Vec<String>,
}

/// A service that turns text into vectors, with the OpenAI-compatible
/// `POST /v1/embeddings` API that Ollama, LM Studio, vLLM and llama.cpp offer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmbedderConfig {
    /// For example `http://localhost:11434/v1/embeddings`. Plain `http://` only.
    pub url: String,
    pub model: String,
    /// The name of an environment variable that holds a bearer token, if the
    /// service wants one. The token itself is never written in the config.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key_env: Option<String>,
}

/// Settings of the API index. Without an embedder, the built-in one is used.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiIndexConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub embedder: Option<EmbedderConfig>,
}

impl ApiIndexConfig {
    fn is_default(&self) -> bool {
        self.embedder.is_none()
    }
}

/// The files and comment leaders of a language that is read without a grammar.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommentSyntax {
    #[serde(default)]
    pub extensions: Vec<String>,
    #[serde(default)]
    pub leaders: Vec<String>,
}

impl TraceConfig {
    fn is_default(&self) -> bool {
        self.exclude.is_empty() && self.languages.is_empty() && self.comments.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
    #[serde(default = "default_format")]
    pub format: u32,
    pub modules: Vec<String>,
    #[serde(default = "default_topology")]
    pub topology: String,
    #[serde(default)]
    pub id_scheme: IdScheme,
    /// The folder, relative to the project, where the documents are written: `<docs_dir>/requirements`,
    /// `<docs_dir>/adr` and so on. A config without it means `specs`; it is written whenever the config is saved.
    #[serde(default = "legacy_docs_dir")]
    pub docs_dir: String,
    #[serde(default, skip_serializing_if = "TraceConfig::is_default")]
    pub trace: TraceConfig,
    /// How the operations of an API are embedded for `oxispec api index`.
    #[serde(default, skip_serializing_if = "ApiIndexConfig::is_default")]
    pub api_index: ApiIndexConfig,
    /// The AI clients that get skills, by id. See `agents::CLIENTS`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub agents: Vec<String>,
    /// The format profile for each node type, by profile name. See `formats`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub formats: BTreeMap<String, String>,
    /// The kinds of documents the project keeps, by node type (see `documents`). Empty: any kind
    /// the enabled modules allow. Set by `oxispec onboard`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub documents: Vec<String>,
    /// Profiles this project defines, by name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub profiles: BTreeMap<String, CustomProfile>,
    /// Node types this project declares, by name. See [`DeclaredType`].
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub types: BTreeMap<String, DeclaredType>,
    /// How tech debt is judged. See `debt`.
    #[serde(default, skip_serializing_if = "DebtConfig::is_default")]
    pub debt: DebtConfig,
    /// Traceability and sign-offs the project must have. See `compliance`.
    #[serde(default, skip_serializing_if = "ComplianceConfig::is_default")]
    pub compliance: ComplianceConfig,
    /// How test cases weigh on a release. See `docs/test-cases.md`.
    #[serde(default, skip_serializing_if = "TestCasesConfig::is_default")]
    pub test_cases: TestCasesConfig,
    /// IDs of the project's own shape, by name, as regular expressions: `TC: "TC-[A-Z]+-[0-9]+"`.
    /// An ID that matches is a known reference even when no node has it. See `refs`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ids: BTreeMap<String, crate::refs::IdPattern>,
    /// IDs of another system, such as Jira keys, by name. See `refs`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub external: BTreeMap<String, crate::refs::ExternalConfig>,
    /// Markdown files that are not read as nodes, by glob from the project folder: templates,
    /// drafts, notes that happen to start with front matter.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ignore: Vec<String>,
    /// Documents whose tables hold nodes, one row each. See `sources`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<crate::sources::SourceConfig>,
    /// The domain that an import gives to the IDs of a spec, by the name of the spec (its folder
    /// or file) or by the prefix of an ID in the source. See `import::domain_for`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub domains: BTreeMap<String, String>,
    /// What the documents are written in, for `search`. See `search`.
    #[serde(default, skip_serializing_if = "SearchConfig::is_default")]
    pub search: SearchConfig,
    /// What the web app is hosted from. See `web`.
    #[serde(default, skip_serializing_if = "WebConfig::is_default")]
    pub web: WebConfig,
}

/// What the web app is hosted from. See `docs/web.md`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WebConfig {
    /// A folder of the project with one folder for each theme: `NAME/theme.css` and
    /// `NAME/theme.json`. The server hosts them as they are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub themes: Option<String>,
    /// A folder of the project with another built front end, hosted in place of the one in the
    /// binary. It needs an `index.html`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_dir: Option<String>,
    /// The browser that makes a PDF (`export --format pdf`): a Chrome, Chromium or Edge, by path
    /// or by the name it has on the path. Without it the usual places are searched.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub browser: Option<String>,
}

impl WebConfig {
    fn is_default(&self) -> bool {
        self.themes.is_none() && self.app_dir.is_none() && self.browser.is_none()
    }

    fn check(&self) -> Result<(), String> {
        for (key, dir) in [("themes", &self.themes), ("app_dir", &self.app_dir)] {
            if let Some(dir) = dir {
                check_docs_dir(dir).map_err(|why| format!("{key}: {why}"))?;
            }
        }
        Ok(())
    }
}

/// The languages the documents are written in. English is the default.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SearchConfig {
    /// The languages of the documents, by code (`en`, `de`, `ja`). The first is the language of a
    /// document that says nothing else.
    #[serde(default = "default_document_languages")]
    pub document_languages: Vec<String>,
    /// Other languages people search in. A query is read in these too, and related words are
    /// written in them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub query_languages: Vec<String>,
    /// The language of the documents that match a glob from the project folder, by glob. The
    /// first glob that matches a file decides, so the order in the file is kept.
    #[serde(default, skip_serializing_if = "Vec::is_empty", with = "in_order")]
    pub paths: Vec<(String, String)>,
}

/// A map of the config file that keeps its order.
mod in_order {
    use serde::de::{MapAccess, Visitor};
    use serde::ser::SerializeMap;
    use serde::{Deserializer, Serializer};

    pub fn serialize<S: Serializer>(v: &[(String, String)], s: S) -> Result<S::Ok, S::Error> {
        let mut map = s.serialize_map(Some(v.len()))?;
        for (k, value) in v {
            map.serialize_entry(k, value)?;
        }
        map.end()
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<(String, String)>, D::Error> {
        struct Ordered;
        impl<'de> Visitor<'de> for Ordered {
            type Value = Vec<(String, String)>;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a map from a glob to a language code")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut out = Vec::new();
                while let Some(entry) = map.next_entry::<String, String>()? {
                    out.push(entry);
                }
                Ok(out)
            }
        }
        d.deserialize_map(Ordered)
    }
}

fn default_document_languages() -> Vec<String> {
    vec!["en".to_string()]
}

impl Default for SearchConfig {
    fn default() -> Self {
        SearchConfig {
            document_languages: default_document_languages(),
            query_languages: Vec::new(),
            paths: Vec::new(),
        }
    }
}

impl SearchConfig {
    fn is_default(&self) -> bool {
        *self == SearchConfig::default()
    }

    /// Why the settings cannot be used, if they cannot.
    pub fn check(&self) -> Result<(), String> {
        if self.document_languages.is_empty() {
            return Err("document_languages needs at least one language, such as `en`".into());
        }
        let known = |code: &str| {
            (2..=3).contains(&code.len()) && code.chars().all(|c| c.is_ascii_lowercase())
        };
        let languages = self
            .document_languages
            .iter()
            .chain(self.query_languages.iter())
            .chain(self.paths.iter().map(|(_, code)| code));
        for code in languages {
            if !known(code) {
                return Err(format!(
                    "`{code}` is not a language code; use two or three lowercase letters, such as `en`, `de` or `ja`"
                ));
            }
        }
        for (glob, code) in &self.paths {
            if !self.document_languages.contains(code) {
                return Err(format!(
                    "paths: `{glob}: {code}` names a language that document_languages does not list"
                ));
            }
        }
        let globs: Vec<String> = self.paths.iter().map(|(g, _)| g.clone()).collect();
        crate::index::ignore_matcher(&globs).map_err(|e| format!("paths: {e}"))?;
        Ok(())
    }
}

/// A standard and level from the built-in list, and rules of the project's own.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComplianceConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub standard: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<crate::compliance::Rule>,
    /// The names under `types:`, copied here when the config is read, so that
    /// a rule may be for a type the project declares.
    #[serde(skip)]
    pub declared_types: Vec<String>,
}

impl ComplianceConfig {
    fn is_default(&self) -> bool {
        self.standard.is_none() && self.level.is_none() && self.rules.is_empty()
    }
}

// spec: REQ-TYPES-0003
/// A node type the project declares under `types:` (ADR-0006). A node of it is
/// not an unknown type; its statuses and fields, when listed, are warnings.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeclaredType {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// The statuses a node of the type may have. Empty: any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub statuses: Vec<String>,
    /// Front matter fields a node of the type is expected to have, from the
    /// fields a profile can require.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<String>,
}

/// Whether a release gate stops a release or only warns.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GateLevel {
    #[default]
    Block,
    Warn,
}

/// Settings for test cases.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TestCasesConfig {
    /// The gate `test-cases-run`: `block` (the default) stops a release whose approved plans have
    /// test cases that did not pass; `warn` only reports them.
    #[serde(default)]
    pub gate: GateLevel,
}

impl TestCasesConfig {
    fn is_default(&self) -> bool {
        *self == TestCasesConfig::default()
    }
}

/// Settings for tech debt items.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DebtConfig {
    /// A live item that nobody has reviewed for this many days is stale.
    #[serde(default = "default_stale_days")]
    pub stale_days: u32,
    /// The most live items a release may have, by severity. A severity that is
    /// not listed has no limit.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub limits: BTreeMap<String, u32>,
}

fn default_stale_days() -> u32 {
    180
}

impl Default for DebtConfig {
    fn default() -> Self {
        DebtConfig {
            stale_days: default_stale_days(),
            limits: BTreeMap::new(),
        }
    }
}

impl DebtConfig {
    fn is_default(&self) -> bool {
        *self == DebtConfig::default()
    }
}

fn default_format() -> u32 {
    FORMAT
}

fn default_topology() -> String {
    "single".to_string()
}

fn legacy_docs_dir() -> String {
    LEGACY_DOCS_DIR.to_string()
}

/// Whether `dir` can be the folder of the documents: a relative path of plain folder names, none
/// of which is hidden, so it cannot reach out of the project or into `.oxispec` or `.git`.
pub fn check_docs_dir(dir: &str) -> Result<(), String> {
    let plain = !dir.is_empty()
        && !dir.contains('\\')
        && !dir.starts_with('/')
        && dir
            .trim_end_matches('/')
            .split('/')
            .all(|part| !part.is_empty() && !part.starts_with('.'))
        && !Path::new(dir).has_root();
    if plain {
        Ok(())
    } else {
        Err(format!(
            "`{dir}` is not a folder inside the project; use a relative path with plain names, such as `oxispec` or `docs/oxispec`"
        ))
    }
}

impl Config {
    pub fn new(modules: Vec<String>, id_scheme: IdScheme) -> Self {
        Self {
            format: FORMAT,
            modules,
            topology: default_topology(),
            id_scheme,
            trace: TraceConfig::default(),
            api_index: ApiIndexConfig::default(),
            agents: Vec::new(),
            formats: BTreeMap::new(),
            documents: Vec::new(),
            profiles: BTreeMap::new(),
            types: BTreeMap::new(),
            debt: DebtConfig::default(),
            compliance: ComplianceConfig::default(),
            test_cases: TestCasesConfig::default(),
            domains: BTreeMap::new(),
            ids: BTreeMap::new(),
            sources: Vec::new(),
            ignore: Vec::new(),
            external: BTreeMap::new(),
            docs_dir: DEFAULT_DOCS_DIR.to_string(),
            search: SearchConfig::default(),
            web: WebConfig::default(),
        }
    }

    // spec: REQ-PROJECT-0004
    /// The folder, relative to the project, for the nodes of one kind: `requirements`, `adr`,
    /// `changes`, `releases`. The architecture model of a project that keeps the old `specs`
    /// folder stays in `architecture/model`, where it always was.
    pub fn dir(&self, sub: &str) -> PathBuf {
        let root = self.docs_dir.trim_end_matches('/');
        if sub == "architecture" && root == LEGACY_DOCS_DIR {
            return PathBuf::from("architecture/model");
        }
        PathBuf::from(root).join(sub)
    }

    pub fn has(&self, module: &str) -> bool {
        self.modules.iter().any(|m| m == module)
    }
}

/// Walks up from `start` to the folder that contains `.oxispec/config.yaml`.
pub fn find_root(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .find(|dir| dir.join(CONFIG_PATH).is_file())
        .map(Path::to_path_buf)
}

fn parse_text(path: &Path, text: &str) -> Result<Config, Error> {
    let mut config: Config =
        serde_saphyr::from_str(text).map_err(|e| Error::Yaml(path.to_path_buf(), e.to_string()))?;
    if config.format > FORMAT {
        return Err(Error::FormatTooNew(
            path.to_path_buf(),
            config.format,
            FORMAT,
        ));
    }
    if let Err(why) = check_docs_dir(&config.docs_dir) {
        return Err(Error::Yaml(path.to_path_buf(), format!("docs_dir: {why}")));
    }
    for (name, domain) in &config.domains {
        if name.trim().is_empty() || !crate::id::is_domain(domain) {
            return Err(Error::Yaml(
                path.to_path_buf(),
                format!(
                    "domains: `{name}: {domain}` is not usable; a domain is letters and digits, in parts joined by hyphens, and each part starts with a letter"
                ),
            ));
        }
    }
    // spec: REQ-FORMAT-0010
    if let Err(why) = crate::index::ignore_matcher(&config.ignore) {
        return Err(Error::Yaml(path.to_path_buf(), format!("ignore: {why}")));
    }
    if let Err(why) = config.search.check() {
        return Err(Error::Yaml(path.to_path_buf(), format!("search: {why}")));
    }
    if let Err(why) = config.web.check() {
        return Err(Error::Yaml(path.to_path_buf(), format!("web: {why}")));
    }
    if let Err(why) = crate::sources::validate(&config.sources) {
        return Err(Error::Yaml(path.to_path_buf(), format!("sources: {why}")));
    }
    if let Err(why) = crate::refs::Refs::new(&config.ids, &config.external) {
        return Err(Error::Yaml(path.to_path_buf(), why.to_string()));
    }
    config.trace.id_patterns = config
        .ids
        .values()
        .map(|p| p.pattern().to_string())
        .collect();
    config.compliance.declared_types = config.types.keys().cloned().collect();
    Ok(config)
}

pub fn load(root: &Path) -> Result<Config, Error> {
    let path = root.join(CONFIG_PATH);
    let text = std::fs::read_to_string(&path).map_err(|e| Error::Io(path.clone(), e))?;
    parse_text(&path, &text)
}

/// The folder, relative to the project at `project`, for the nodes of one kind. See [`Config::dir`].
pub fn node_dir(project: &Path, sub: &str) -> Result<PathBuf, Error> {
    Ok(load(project)?.dir(sub))
}

pub fn save(root: &Path, config: &Config) -> Result<(), Error> {
    let path = root.join(CONFIG_PATH);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| Error::Io(dir.to_path_buf(), e))?;
    }
    let text =
        serde_saphyr::to_string(config).map_err(|e| Error::Yaml(path.clone(), e.to_string()))?;
    std::fs::write(&path, text).map_err(|e| Error::Io(path, e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path() -> &'static Path {
        Path::new(CONFIG_PATH)
    }

    // verifies: REQ-IDS-0001.S4
    #[test]
    fn a_pattern_that_is_not_a_regular_expression_is_refused_with_its_key() {
        let err = parse_text(path(), "modules: [core]\nids:\n  TC: 'TC-['\n").unwrap_err();
        assert!(err.to_string().contains("ids.TC"), "{err}");
        let err = parse_text(
            path(),
            "modules: [core]\nexternal:\n  KAN:\n    pattern: 'KAN-[0-9]+'\n    url: https://x.example/browse\n",
        )
        .unwrap_err();
        assert!(err.to_string().contains("external.KAN"), "{err}");
    }

    // verifies: REQ-IDS-0005.S3
    #[test]
    fn a_key_the_long_form_of_a_pattern_does_not_have_is_refused() {
        let err = parse_text(
            path(),
            "modules: [core]\nids:\n  T: { pattern: 'T[0-9]{2}', nodes: true }\n",
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("nodes") && err.contains("node"), "{err}");
        let config = parse_text(
            path(),
            "modules: [core]\nids:\n  T: { pattern: 'T[0-9]{2}', node: true }\n  TC: 'TC-[0-9]+'\n",
        )
        .unwrap();
        assert!(config.ids["T"].needs_node());
        assert!(!config.ids["TC"].needs_node());
    }

    #[test]
    fn config_from_iteration_one_still_loads() {
        // No `format` and no `id_scheme`.
        let c = parse_text(path(), "modules:\n- core\n- specs\ntopology: single\n").unwrap();
        assert_eq!(c.format, FORMAT);
        assert_eq!(c.id_scheme, IdScheme::Sequential);
        assert!(c.has("specs"));
    }

    #[test]
    fn a_newer_format_is_refused() {
        let e = parse_text(path(), "format: 99\nmodules: [core]\n").unwrap_err();
        let message = e.to_string();
        assert!(message.contains("format 99"), "{message}");
        assert!(message.contains("upgrade oxispec"), "{message}");
    }

    #[test]
    fn the_current_format_and_scheme_survive_a_round_trip() {
        let config = Config::new(vec!["core".into(), "specs".into()], IdScheme::Random);
        let text = serde_saphyr::to_string(&config).unwrap();
        assert!(text.contains("format: 1"), "{text}");
        assert!(text.contains("id_scheme: random"), "{text}");
        assert_eq!(parse_text(path(), &text).unwrap(), config);
    }

    #[test]
    fn an_unknown_scheme_is_an_error() {
        let e = parse_text(path(), "modules: [core]\nid_scheme: lucky\n").unwrap_err();
        assert!(matches!(e, Error::Yaml(..)), "{e}");
    }

    // verifies: REQ-SEARCH-0006.S4
    #[test]
    fn the_languages_of_the_documents_are_read_in_order_and_checked() {
        let config = parse_text(
            path(),
            "modules: [core]\nsearch:\n  document_languages: [en, de]\n  paths:\n    'docs/de/**': de\n    'docs/**': en\n",
        )
        .unwrap();
        assert_eq!(config.search.document_languages, ["en", "de"]);
        assert_eq!(
            config.search.paths[0].0, "docs/de/**",
            "the order of the file is kept"
        );
        let err = parse_text(
            path(),
            "modules: [core]\nsearch:\n  paths:\n    'docs/de/**': de\n",
        )
        .unwrap_err();
        assert!(err.to_string().contains("document_languages"), "{err}");
        let err = parse_text(
            path(),
            "modules: [core]\nsearch:\n  document_languages: []\n",
        )
        .unwrap_err();
        assert!(err.to_string().contains("search"), "{err}");
        let err = parse_text(
            path(),
            "modules: [core]\nsearch:\n  document_languages: [German]\n",
        )
        .unwrap_err();
        assert!(err.to_string().contains("German"), "{err}");
        assert_eq!(
            parse_text(path(), "modules: [core]\n").unwrap().search,
            SearchConfig::default()
        );
    }
}
