//! The node model: one markdown file with YAML frontmatter is one node.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Frontmatter as written by authors. Unknown keys are ignored.
#[derive(Debug, Default, Deserialize)]
pub struct Frontmatter {
    pub id: Option<String>,
    #[serde(rename = "type")]
    pub ty: Option<String>,
    pub status: Option<String>,
    pub owner: Option<String>,
    pub approved_by: Option<String>,
    pub approved_on: Option<String>,
    /// The version a release node stands for.
    pub version: Option<String>,
    /// When a decision was last updated (`YYYY-MM-DD`).
    pub date: Option<String>,
    #[serde(rename = "decision-makers")]
    pub decision_makers: Option<OneOrMany>,
    /// How serious a debt item is.
    pub severity: Option<String>,
    /// When a debt item is due (`YYYY-MM-DD`).
    pub due: Option<String>,
    /// What it takes to pay a debt item off, and what it costs while it stays.
    pub cost: Option<String>,
    pub interest: Option<String>,
    /// How likely a risk is and how much it would matter, and when to look at it again.
    pub likelihood: Option<String>,
    pub impact: Option<String>,
    pub review: Option<String>,
    /// How a test case is run: `manual`, `automated` or `planned` (ADR-0008).
    #[serde(default, deserialize_with = "scalar")]
    pub automation: Option<String>,
    /// How much a test case matters. Free text; a number is read as text.
    #[serde(default, deserialize_with = "scalar")]
    pub priority: Option<String>,
    /// Who ran a run of test cases, what was tested and where (ADR-0008).
    #[serde(default, deserialize_with = "scalar")]
    pub run_by: Option<String>,
    #[serde(default, deserialize_with = "scalar")]
    pub commit: Option<String>,
    #[serde(default, deserialize_with = "scalar")]
    pub environment: Option<String>,
    #[serde(default)]
    pub links: BTreeMap<String, OneOrMany>,
    /// Other names the node answers to, such as the ID it had in another tool.
    pub aliases: Option<OneOrMany>,
    /// A title written in the frontmatter. Only search reads it.
    pub title: Option<String>,
    /// The language the document is written in, such as `de`. Only search reads it.
    pub language: Option<String>,
}

/// A plain value as text, so that `priority: 1` reads as `"1"` and does not make the whole
/// front matter unreadable.
fn scalar<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Scalar {
        Text(String),
        Int(i64),
        Float(f64),
        Bool(bool),
    }
    Ok(Option::<Scalar>::deserialize(d)?.map(|s| match s {
        Scalar::Text(t) => t,
        Scalar::Int(i) => i.to_string(),
        Scalar::Float(f) => f.to_string(),
        Scalar::Bool(b) => b.to_string(),
    }))
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum OneOrMany {
    One(String),
    Many(Vec<String>),
}

impl OneOrMany {
    pub fn into_vec(self) -> Vec<String> {
        match self {
            OneOrMany::One(s) => vec![s],
            OneOrMany::Many(v) => v,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Scenario {
    pub name: String,
    /// Raw text of a trailing `{#anchor}` on the heading. The checks validate it.
    pub anchor: Option<String>,
    pub line: usize,
    /// The step keywords in the order written (`given`, `when`, `then`, `and`, `but`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<String>,
    /// Status codes the scenario says the API responds with (`responds with 404`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub responds: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RequirementBlock {
    pub name: String,
    pub line: usize,
    /// The description contains SHALL or MUST.
    pub has_normative: bool,
    /// The description, on one line. The style checks read it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub statement: String,
    pub scenarios: Vec<Scenario>,
}

/// One line of a fenced `claims` block, as written. [`crate::claims`] reads it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClaimLine {
    pub line: usize,
    pub text: String,
}

/// A `##` or `###` heading, for the checks that need to know what sections a node has.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Heading {
    pub level: u8,
    pub text: String,
    pub line: usize,
}

/// The text of a fenced `vocabulary` block and the line it starts on.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextBlock {
    pub line: usize,
    pub text: String,
}

/// One checkbox under the `## Tasks` heading of a change set: `- [x] 1.2 Guard (REQ-POST-0003.S2)`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    /// The number the task starts with (`1.2`), when it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<String>,
    /// The text after the checkbox and the number.
    pub text: String,
    pub done: bool,
    pub line: usize,
    /// IDs written in the text (`REQ-POST-0003`, `REQ-POST-0003.S2`), in the order written.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Node {
    pub id: String,
    #[serde(rename = "type")]
    pub ty: String,
    pub status: Option<String>,
    pub owner: Option<String>,
    /// Who approved a change set, and when (`YYYY-MM-DD`).
    pub approved_by: Option<String>,
    pub approved_on: Option<String>,
    /// The version of a release node, as written in its frontmatter.
    pub version: Option<String>,
    /// When a decision was last updated, as written in its frontmatter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    /// Who made a decision, as written in its frontmatter.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub decision_makers: Vec<String>,
    /// For a debt item: how serious it is, when it is due, and what it costs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub severity: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interest: Option<String>,
    /// For a risk: how likely it is, how much it would matter, and when to review it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub likelihood: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub impact: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review: Option<String>,
    /// The first `# ` heading, without a leading `ID: `.
    pub title: Option<String>,
    /// The `title:` of the frontmatter, when there is one. Search reads it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub front_title: Option<String>,
    /// The `language:` of the frontmatter, when there is one. Search reads it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub front_language: Option<String>,
    /// Path relative to the project root.
    pub path: PathBuf,
    /// Link kind to target IDs, for example `decided-by` to `[ADR-0007]`.
    pub links: BTreeMap<String, Vec<String>>,
    /// Other names the node answers to, such as the ID it had in another tool.
    /// A link, a code marker or `show` may use one in place of the ID.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    pub requirements: Vec<RequirementBlock>,
    /// Lines of `claims` blocks, for the consistency checks.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub claims: Vec<ClaimLine>,
    /// `vocabulary` blocks, which declare the variables claims talk about.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub vocabulary: Vec<TextBlock>,
    /// `statemachine` blocks, read by [`crate::machines`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub machines: Vec<TextBlock>,
    /// `architecture` blocks, read by [`crate::architecture`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub architecture: Vec<TextBlock>,
    /// `entity` blocks, read by [`crate::entities`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entities: Vec<TextBlock>,
    /// The tasks of a change set: the checkboxes under its `## Tasks` heading.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tasks: Vec<Task>,
    /// Headings of level 2 and 3 outside code blocks.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub headings: Vec<Heading>,
    /// BLAKE3 hash of everything after the frontmatter, to see that the text changed.
    #[serde(default)]
    pub body_hash: String,
    /// For a node that is a part of a document (a row of a table), where it is. `None` for a node
    /// that is a file. See `sources`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<Origin>,
    /// Other cells of the row of a sourced node, by the name the config gives.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<String, String>,
    /// The rows of a run of test cases (`test-run`), see [`crate::testruns`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<crate::testruns::RunRow>,
}

/// The lines of a document that a sourced node is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Origin {
    /// `table` for a row of a table.
    pub kind: String,
    /// The first and last line, counted from 1.
    pub line: usize,
    pub end_line: usize,
}

impl Node {
    /// How many tasks are done and how many there are.
    pub fn progress(&self) -> (usize, usize) {
        (
            self.tasks.iter().filter(|t| t.done).count(),
            self.tasks.len(),
        )
    }

    /// True when some scenario heading in this node carries the anchor.
    pub fn has_scenario(&self, anchor: &str) -> bool {
        self.requirements
            .iter()
            .flat_map(|r| &r.scenarios)
            .any(|s| s.anchor.as_deref() == Some(anchor))
    }
}

// spec: REQ-TYPES-0001
/// How a test case may be run (`automation:`), see ADR-0008.
pub const AUTOMATIONS: &[&str] = &["manual", "automated", "planned"];

/// Node types known to this version. Others get a warning, not an error,
/// because later modules add types.
pub const KNOWN_TYPES: &[&str] = &[
    "requirement",
    "adr",
    "decision",
    "test-case",
    "standard",
    "api",
    "state-machine",
    "diagram",
    "term",
    "change",
    "system",
    "container",
    "component",
    "person",
    "deployment-environment",
    "release",
    "vocabulary",
    "debt",
    "prd",
    "risk",
    "test-plan",
    "entity",
    "user-story",
    "use-case",
    "business-rule",
    "open-question",
    "threat",
    "epic",
    "statement",
    "test-run",
];

/// Link kinds known to this version (design section 4). Others get a
/// warning, which catches typos while leaving room for later modules.
pub const KNOWN_LINK_KINDS: &[&str] = &[
    "satisfies",
    "verifies",
    "implements",
    "decided-by",
    "supersedes",
    "amends",
    "clarifies",
    "refines",
    "governed-by",
    "describes",
    "overrides",
    "conflicts-with",
    "depends-on",
    "changes",
    "includes",
    "arises-from",
    "mitigated-by",
    "covers",
    "about",
    "relates-to",
    "runs",
];
