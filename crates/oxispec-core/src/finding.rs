//! Findings reported by the parser and the checks.

use std::path::{Path, PathBuf};

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Serialize)]
pub struct Finding {
    pub code: &'static str,
    pub severity: Severity,
    pub message: String,
    pub path: Option<PathBuf>,
    pub line: Option<usize>,
    pub id: Option<String>,
    /// Other places, as (file, node ID), of a finding that is reported once for many nodes.
    /// A report limited to changed files looks at these too. It is not part of the output.
    #[serde(skip)]
    pub also: Vec<(PathBuf, String)>,
    /// What stays the same of a message that also counts or quotes other files. A comparison of
    /// two states uses it in place of the message. It is not part of the output.
    #[serde(skip)]
    pub subject: Option<String>,
}

impl Finding {
    pub fn new(code: &'static str, severity: Severity, message: impl Into<String>) -> Self {
        Self {
            code,
            severity,
            message: message.into(),
            path: None,
            line: None,
            id: None,
            also: Vec::new(),
            subject: None,
        }
    }

    pub fn error(code: &'static str, message: impl Into<String>) -> Self {
        Self::new(code, Severity::Error, message)
    }

    pub fn warning(code: &'static str, message: impl Into<String>) -> Self {
        Self::new(code, Severity::Warning, message)
    }

    pub fn info(code: &'static str, message: impl Into<String>) -> Self {
        Self::new(code, Severity::Info, message)
    }

    pub fn at(mut self, path: &Path, line: Option<usize>) -> Self {
        self.path = Some(path.to_path_buf());
        self.line = line;
        self
    }

    pub fn node(mut self, id: &str) -> Self {
        self.id = Some(id.to_string());
        self
    }
}

/// Every check code with a one-line meaning, for reports. Kept in step with
/// the table in docs/format.md by a test.
pub const CODES: &[(&str, &str)] = &[
    ("E001", "Two nodes have the same ID"),
    ("E002", "A link points to a node that does not exist"),
    ("E003", "Frontmatter has `id` or `type`, but not both"),
    ("E004", "`supersedes` links form a cycle"),
    ("E005", "An ID is not valid"),
    ("E006", "A requirement has no scenario"),
    ("E007", "A requirement has no SHALL or MUST"),
    ("E008", "A requirement node has no `### Requirement:` block"),
    ("E009", "A link points to a scenario that does not exist"),
    ("E010", "A scenario anchor is used twice in one file"),
    ("E011", "A scenario anchor is not letters and digits"),
    (
        "E012",
        "A change set has no status, or one that is not in the lifecycle",
    ),
    (
        "E013",
        "A change set is approved or merged but has no `approved_by`",
    ),
    (
        "E014",
        "A code annotation refers to a node that does not exist",
    ),
    (
        "E015",
        "A code annotation refers to a scenario that does not exist",
    ),
    (
        "E016",
        "A link between a spec and code is suspect: either one changed since it was confirmed",
    ),
    ("E017", "A claim cannot be read"),
    ("E018", "A vocabulary block cannot be read"),
    (
        "E019",
        "Claims conflict: in some context, no value satisfies them all",
    ),
    ("E020", "A state machine cannot be read"),
    ("E021", "A state machine names a state it does not declare"),
    (
        "E022",
        "A state machine has two transitions on one event that can both apply",
    ),
    (
        "E023",
        "A state machine breaks a property, with the path that does it",
    ),
    (
        "E024",
        "A state machine links to a node that does not exist",
    ),
    ("E025", "An architecture block cannot be read"),
    (
        "E026",
        "An architecture element, environment or rule refers to something that is not right",
    ),
    (
        "E027",
        "An architecture rule is broken, with the path that breaks it",
    ),
    (
        "E028",
        "A section that the node's format profile requires is missing",
    ),
    (
        "E029",
        "A front matter field that the node's format profile requires is missing",
    ),
    (
        "E030",
        "A status is missing or not one that the node's format profile allows",
    ),
    (
        "E031",
        "The config names a format profile that does not exist or is not valid",
    ),
    (
        "E032",
        "A debt item has a status, severity or date that is not valid",
    ),
    (
        "E033",
        "A requirement is not worded the way its style asks (EARS or user story)",
    ),
    (
        "E034",
        "A scenario does not have the steps its style asks (Gherkin)",
    ),
    (
        "E035",
        "A node lacks a link the project's compliance rules ask for",
    ),
    (
        "E036",
        "A node lacks the sign-off the project's compliance rules ask for",
    ),
    (
        "E037",
        "The compliance settings in the config are not valid",
    ),
    ("W001", "Unknown node type"),
    (
        "W002",
        "Frontmatter is not valid YAML, so the file was skipped. The finding is at the line of the error and says when a value needs quotes (a title with `: ` in it)",
    ),
    ("W003", "A file could not be read"),
    ("W004", "Unknown link kind"),
    (
        "W005",
        "A SHOULD claim cannot hold in a context where other claims apply",
    ),
    (
        "W006",
        "A claim never applies, because its scope can never hold",
    ),
    ("W007", "A state cannot be reached from the initial state"),
    ("W008", "A state has no way out and is not final"),
    ("W009", "A container has no owner or no technology"),
    ("W010", "A container runs in no deployment environment"),
    (
        "W011",
        "A decision is marked superseded, but no decision in force supersedes it",
    ),
    (
        "E038",
        "A risk has a status, likelihood, impact or date that is not valid",
    ),
    (
        "E039",
        "A risk is accepted but no person is named in `approved_by`",
    ),
    ("E040", "A test plan has a status or date that is not valid"),
    (
        "E041",
        "An entity block cannot be read, has no name, or shares its name with another entity",
    ),
    (
        "E042",
        "An alias is not a valid ID, is the ID of another node, or is an alias of two nodes",
    ),
    ("E043", "A run of test cases has no `run_by`"),
    (
        "E044",
        "A run of test cases has a status that is not running or done",
    ),
    (
        "E045",
        "A run of test cases names an ID that is not a test case",
    ),
    (
        "E046",
        "A run of test cases gives a result that is not passed, failed or blocked",
    ),
    (
        "W012",
        "A decision is superseded by another, but its status still says it is in force",
    ),
    ("W013", "A debt item that is still to be paid has no owner"),
    ("W014", "A debt item is past its due date"),
    (
        "W015",
        "A debt item has not been reviewed for longer than the project allows",
    ),
    ("W016", "A debt item does not say what it arises from"),
    ("W017", "A risk that is still live has no owner"),
    ("W018", "A live risk is past its review date"),
    (
        "W019",
        "A risk is being mitigated but no `mitigated-by` link says by what",
    ),
    ("W020", "A test plan covers nothing"),
    (
        "W021",
        "A requirement is accepted but no approved test plan covers it",
    ),
    (
        "W022",
        "A live risk at a high level is covered by no approved test plan",
    ),
    (
        "W023",
        "An operation states no 401 or 403 response, though other operations do",
    ),
    ("W024", "A node is `about` something that is not an entity"),
    (
        "W025",
        "An attribute of an entity has no field in the code that represents it",
    ),
    (
        "W026",
        "A node is about an entity that changed since the node was confirmed",
    ),
    (
        "W027",
        "A task of a change set names a node or scenario that does not exist",
    ),
    (
        "W028",
        "A change set is merged but some of its tasks are still open",
    ),
    (
        "W029",
        "The requirements of one domain are in more than one folder",
    ),
    (
        "W030",
        "A row of a table that `sources:` reads has no ID, so it is not a node",
    ),
    (
        "W031",
        "Frontmatter has an `id` but no `type`, so the file is not a node",
    ),
    (
        "W032",
        "A node of a type declared under `types:` has no status or one the type does not list",
    ),
    (
        "W033",
        "A node of a type declared under `types:` has no field that the type lists",
    ),
    ("W034", "A test case verifies nothing"),
    (
        "W035",
        "A test case is marked `automated`, but no test in code names it",
    ),
    (
        "W036",
        "A test case is marked `manual`, but a test in code names it",
    ),
    (
        "W037",
        "A test case has an `automation` that is not manual, automated or planned",
    ),
    (
        "W038",
        "A run of test cases that was done has rows that changed in a later commit",
    ),
    ("I001", "A link to another project is not checked"),
    (
        "I002",
        "A claim says nothing that another claim does not already say",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Codes written as string literals in the sources.
    fn codes_in(source: &str) -> Vec<String> {
        let bytes = source.as_bytes();
        let mut found = Vec::new();
        for i in 0..bytes.len().saturating_sub(6) {
            let w = &bytes[i..i + 6];
            if w[0] == b'"'
                && matches!(w[1], b'E' | b'W' | b'I')
                && w[2..5].iter().all(u8::is_ascii_digit)
                && w[5] == b'"'
            {
                found.push(String::from_utf8_lossy(&w[1..5]).into_owned());
            }
        }
        found
    }

    #[test]
    fn the_table_matches_the_checks_and_the_docs() {
        let sources = [
            include_str!("check.rs"),
            include_str!("parse.rs"),
            include_str!("graph.rs"),
            include_str!("index.rs"),
            include_str!("trace.rs"),
            include_str!("suspect.rs"),
            include_str!("testruns.rs"),
            include_str!("diff.rs"),
        ];
        let docs = include_str!("../../../docs/format.md");
        let known: Vec<&str> = CODES.iter().map(|(c, _)| *c).collect();
        for source in sources {
            for code in codes_in(source) {
                assert!(known.contains(&code.as_str()), "{code} is not in CODES");
            }
        }
        for (code, _) in CODES {
            assert!(
                docs.contains(&format!("| {code} |")),
                "{code} is not in docs/format.md"
            );
        }
    }
}
