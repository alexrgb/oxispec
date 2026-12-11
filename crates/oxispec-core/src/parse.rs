//! Parsing a markdown file with frontmatter into a node.

use std::ops::Range;
use std::path::Path;

use crate::finding::Finding;
use crate::node::{
    ClaimLine, Frontmatter, Heading, Node, OneOrMany, RequirementBlock, Scenario, Task, TextBlock,
};

/// Where the frontmatter sits in a file.
pub struct FrontmatterSpan {
    /// The YAML text between the two `---` lines.
    pub yaml: Range<usize>,
    /// Byte offset where the body starts.
    pub body_start: usize,
    /// Number of lines before the body, including both `---` lines.
    pub lines_before_body: usize,
}

pub fn frontmatter_span(text: &str) -> Option<FrontmatterSpan> {
    let mut lines = text.split_inclusive('\n');
    let first = lines.next()?;
    // Editors on Windows can put a byte order mark before the first line.
    if first.trim_start_matches('\u{feff}').trim_end() != "---" {
        return None;
    }
    let yaml_start = first.len();
    let mut offset = yaml_start;
    // `lines` starts at the second line of the file.
    for (line_no, line) in (2usize..).zip(lines) {
        if line.trim_end() == "---" {
            return Some(FrontmatterSpan {
                yaml: yaml_start..offset,
                body_start: offset + line.len(),
                lines_before_body: line_no,
            });
        }
        offset += line.len();
    }
    None
}

/// Splits `---` delimited frontmatter from the body.
/// Returns the YAML text, the body, and the number of lines before the body.
pub fn split_frontmatter(text: &str) -> Option<(&str, &str, usize)> {
    let span = frontmatter_span(text)?;
    Some((
        &text[span.yaml],
        &text[span.body_start..],
        span.lines_before_body,
    ))
}

fn has_normative(line: &str) -> bool {
    line.split(|c: char| !c.is_ascii_alphanumeric())
        .any(|w| w == "SHALL" || w == "MUST")
}

/// The first `# ` heading outside code fences.
fn first_heading(body: &str) -> Option<String> {
    let mut in_fence = false;
    for line in body.lines() {
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            in_fence = !in_fence;
        } else if !in_fence
            && let Some(heading) = line.strip_prefix("# ")
            && !heading.trim().is_empty()
        {
            return Some(heading.trim().to_string());
        }
    }
    None
}

/// Splits a trailing `{#anchor}` off a scenario heading.
fn split_anchor(heading: &str) -> (String, Option<String>) {
    let s = heading.trim();
    if let Some(rest) = s.strip_suffix('}')
        && let Some(pos) = rest.rfind("{#")
    {
        let name = rest[..pos].trim_end().to_string();
        return (name, Some(rest[pos + 2..].to_string()));
    }
    (s.to_string(), None)
}

/// Finds `### Requirement:` blocks and their `#### Scenario:` children.
/// Lines inside code fences are ignored.
/// The `##` and `###` headings outside code blocks.
pub fn parse_headings(body: &str, line_offset: usize) -> Vec<Heading> {
    let mut headings = Vec::new();
    let mut in_fence = false;
    for (i, line) in body.lines().enumerate() {
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        let level = line.chars().take_while(|&c| c == '#').count();
        if (2..=3).contains(&level)
            && let Some(text) = line[level..].strip_prefix(' ')
        {
            headings.push(Heading {
                level: level as u8,
                text: text.trim().trim_end_matches('#').trim().to_string(),
                line: line_offset + i + 1,
            });
        }
    }
    headings
}

/// The checkboxes under a `## Tasks` heading, until the next `##` heading. Code blocks are skipped.
/// A task may start with a number (`1.2`) and may write IDs, which [`Task::refs`] keeps.
pub fn parse_tasks(body: &str, line_offset: usize) -> Vec<Task> {
    let mut tasks = Vec::new();
    let mut in_fence = false;
    let mut in_tasks = false;
    for (i, line) in body.lines().enumerate() {
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        if let Some(h) = line.strip_prefix("## ") {
            in_tasks = h.trim().eq_ignore_ascii_case("tasks");
            continue;
        }
        if !in_tasks {
            continue;
        }
        let Some(rest) = t.strip_prefix(['-', '*']) else {
            continue;
        };
        let rest = rest.trim_start();
        let (done, text) = if let Some(r) = rest.strip_prefix("[ ]") {
            (false, r)
        } else if let Some(r) = rest
            .strip_prefix("[x]")
            .or_else(|| rest.strip_prefix("[X]"))
        {
            (true, r)
        } else {
            continue;
        };
        let text = text.trim();
        let word: &str = text.split_whitespace().next().unwrap_or("");
        let numbered = word.starts_with(|c: char| c.is_ascii_digit())
            && word
                .trim_end_matches(['.', ')'])
                .chars()
                .all(|c| c.is_ascii_digit() || c == '.');
        let (number, text) = if numbered {
            (
                Some(word.trim_end_matches(['.', ')']).to_string()),
                text[word.len()..].trim_start(),
            )
        } else {
            (None, text)
        };
        tasks.push(Task {
            number,
            text: text.to_string(),
            done,
            line: line_offset + i + 1,
            refs: task_refs(text),
        });
    }
    tasks
}

/// The IDs written in a task: words that begin with capitals (`REQ-`, `CHG-`), with an optional
/// scenario (`.S2`). Words such as `pre-commit` or `e2e` are not taken for IDs.
fn task_refs(text: &str) -> Vec<String> {
    let mut refs: Vec<String> = Vec::new();
    for word in text
        .split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | ':' | '_' | '/')))
    {
        let word = word.trim_end_matches(['.', ':']);
        let Some(parsed) = crate::id::parse(word) else {
            continue;
        };
        let first = parsed.base.split('-').next().unwrap_or("");
        let capitals = first.len() >= 2
            && first
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
        if capitals && !refs.iter().any(|r| r == word) {
            refs.push(word.to_string());
        }
    }
    refs
}

/// The step keyword a line starts with, if it is a step: `- **WHEN** x`,
/// `Given x` and `* And x` all are.
fn step_keyword(line: &str) -> Option<&'static str> {
    let t = line
        .trim()
        .trim_start_matches(['-', '*', '+'])
        .trim_start()
        .trim_start_matches("**")
        .trim_start();
    let word: String = t
        .chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect::<String>()
        .to_ascii_lowercase();
    ["given", "when", "then", "and", "but"]
        .into_iter()
        .find(|k| *k == word)
}

/// The text of a `### Requirement:` block, split into its statement and scenarios.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct RequirementText {
    pub name: String,
    /// The markdown between the heading and the first scenario.
    pub statement: String,
    pub scenarios: Vec<ScenarioText>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ScenarioText {
    pub name: String,
    pub anchor: Option<String>,
    /// What is under the heading, or under the `Scenario:` line of a `gherkin` fence.
    pub text: String,
}

/// The blocks that [`parse_requirements`] finds in `body`, each with its text.
// spec: REQ-SEARCH-0004
pub fn requirement_texts(body: &str) -> Vec<RequirementText> {
    let lines: Vec<&str> = body.lines().collect();
    parse_requirements(body, 0)
        .into_iter()
        .map(|b| RequirementText {
            name: b.name,
            // `line` counts from 1, so it is the index of the line after the heading.
            statement: markdown_until_next_part(&lines[b.line..]),
            scenarios: b
                .scenarios
                .into_iter()
                .map(|s| {
                    let after = &lines[s.line..];
                    let text = if lines[s.line - 1].starts_with("#### Scenario:") {
                        markdown_until_next_part(after)
                    } else {
                        gherkin_until_next_scenario(after)
                    };
                    ScenarioText {
                        name: s.name,
                        anchor: s.anchor,
                        text,
                    }
                })
                .collect(),
        })
        .collect()
}

fn is_fence(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with("```") || t.starts_with("~~~")
}

fn is_gherkin_fence(line: &str) -> bool {
    is_fence(line)
        && line
            .trim_start()
            .trim_start_matches(['`', '~'])
            .trim()
            .eq_ignore_ascii_case("gherkin")
}

/// The lines up to a heading of level 4 or higher, or to a `gherkin` fence.
fn markdown_until_next_part(lines: &[&str]) -> String {
    let mut in_fence = false;
    let mut out = Vec::new();
    for line in lines {
        if is_fence(line) {
            if !in_fence && is_gherkin_fence(line) {
                break;
            }
            in_fence = !in_fence;
        } else if !in_fence {
            let level = line.len() - line.trim_start_matches('#').len();
            if (1..=4).contains(&level) && line[level..].starts_with(' ') {
                break;
            }
        }
        out.push(*line);
    }
    out.join("\n").trim().to_string()
}

/// The steps of a scenario in a `gherkin` fence, without their common indent. Tags just
/// before the next scenario belong to that one and are left out.
fn gherkin_until_next_scenario(lines: &[&str]) -> String {
    let mut out: Vec<&str> = lines
        .iter()
        .copied()
        .take_while(|line| {
            let t = line.trim_start();
            !(is_fence(line)
                || ["Scenario:", "Scenario Outline:", "Example:", "Rule:"]
                    .iter()
                    .any(|k| t.starts_with(k)))
        })
        .collect();
    while out.last().is_some_and(|l| {
        let t = l.trim();
        t.is_empty() || t.starts_with('@')
    }) {
        out.pop();
    }
    let indent = out
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.len() - l.trim_start().len())
        .min()
        .unwrap_or(0);
    out.iter()
        .map(|l| l.get(indent..).unwrap_or("").trim_end())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Finds `### Requirement:` blocks and their scenarios: `#### Scenario:`
/// headings, and `Scenario:` lines in a `gherkin` fence. Other code fences
/// are ignored.
pub fn parse_requirements(body: &str, line_offset: usize) -> Vec<RequirementBlock> {
    let mut blocks: Vec<RequirementBlock> = Vec::new();
    let mut in_fence = false;
    let mut in_gherkin = false;
    let mut in_description = false;
    let mut in_scenario = false;
    let mut statement: Vec<&str> = Vec::new();
    let finish = |blocks: &mut Vec<RequirementBlock>, statement: &mut Vec<&str>| {
        if let Some(b) = blocks.last_mut()
            && b.statement.is_empty()
        {
            b.statement = statement.join(" ");
        }
        statement.clear();
    };
    for (i, line) in body.lines().enumerate() {
        let n = line_offset + i + 1;
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            if in_fence {
                if in_gherkin {
                    in_scenario = false;
                }
                in_fence = false;
                in_gherkin = false;
            } else {
                in_fence = true;
                in_gherkin = t
                    .trim_start_matches(['`', '~'])
                    .trim()
                    .eq_ignore_ascii_case("gherkin");
            }
            continue;
        }
        if in_fence {
            if in_gherkin && let Some(b) = blocks.last_mut() {
                let rest = t
                    .strip_prefix("Scenario Outline:")
                    .or_else(|| t.strip_prefix("Scenario:"))
                    .or_else(|| t.strip_prefix("Example:"));
                if let Some(heading) = rest {
                    let (name, anchor) = split_anchor(heading);
                    b.scenarios.push(Scenario {
                        name,
                        anchor,
                        line: n,
                        steps: Vec::new(),
                        responds: Vec::new(),
                    });
                    in_scenario = true;
                } else if in_scenario
                    && let Some(k) = step_keyword(line)
                    && let Some(s) = b.scenarios.last_mut()
                {
                    s.steps.push(k.to_string());
                }
            }
            continue;
        }
        if let Some(name) = line.strip_prefix("### Requirement:") {
            finish(&mut blocks, &mut statement);
            blocks.push(RequirementBlock {
                name: name.trim().to_string(),
                line: n,
                has_normative: false,
                statement: String::new(),
                scenarios: Vec::new(),
            });
            in_description = true;
            in_scenario = false;
        } else if let Some(heading) = line.strip_prefix("#### Scenario:") {
            finish(&mut blocks, &mut statement);
            if let Some(b) = blocks.last_mut() {
                let (name, anchor) = split_anchor(heading);
                b.scenarios.push(Scenario {
                    name,
                    anchor,
                    line: n,
                    steps: Vec::new(),
                    responds: Vec::new(),
                });
            }
            in_description = false;
            in_scenario = true;
        } else if line.starts_with('#') {
            finish(&mut blocks, &mut statement);
            in_description = false;
            in_scenario = false;
        } else if in_description {
            if has_normative(line)
                && let Some(b) = blocks.last_mut()
            {
                b.has_normative = true;
            }
            if !line.trim().is_empty() {
                statement.push(line.trim());
            }
        } else if in_scenario
            && let Some(k) = step_keyword(line)
            && let Some(s) = blocks.last_mut().and_then(|b| b.scenarios.last_mut())
        {
            s.steps.push(k.to_string());
            if let Some(code) = response_code(line) {
                s.responds.push(code);
            }
        }
    }
    finish(&mut blocks, &mut statement);
    blocks
}

/// The status code in a step such as `the API responds with 404: No such order`.
fn response_code(line: &str) -> Option<String> {
    let rest = line.split_once("responds with ")?.1.trim_start();
    let code: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric())
        .collect();
    (code.len() == 3
        && code
            .bytes()
            .all(|b| b.is_ascii_digit() || b == b'X' || b == b'x')
        || code == "default")
        .then_some(code)
}

/// The fenced blocks of a node that other modules read.
pub struct Blocks {
    pub claims: Vec<ClaimLine>,
    pub vocabulary: Vec<TextBlock>,
    pub machines: Vec<TextBlock>,
    pub architecture: Vec<TextBlock>,
    pub entities: Vec<TextBlock>,
}

/// Reads the lines of fenced `claims` blocks and the text of `vocabulary`,
/// `statemachine` and `architecture` blocks. Blocks inside other fences are not read.
pub fn parse_blocks(body: &str, line_offset: usize) -> Blocks {
    enum In {
        Nothing,
        Other,
        Claims,
        Vocabulary,
        Machine,
        Architecture,
        Entity,
    }
    let mut state = In::Nothing;
    let mut claims = Vec::new();
    let mut vocabulary: Vec<TextBlock> = Vec::new();
    let mut machines: Vec<TextBlock> = Vec::new();
    let mut architecture: Vec<TextBlock> = Vec::new();
    let mut entities: Vec<TextBlock> = Vec::new();
    for (i, line) in body.lines().enumerate() {
        let n = line_offset + i + 1;
        let t = line.trim();
        let fence = t.starts_with("```") || t.starts_with("~~~");
        state = match (state, fence) {
            (In::Nothing, true) => match t.strip_prefix("```").map(str::trim) {
                Some("claims") => In::Claims,
                Some("vocabulary") => {
                    vocabulary.push(TextBlock {
                        line: n + 1,
                        text: String::new(),
                    });
                    In::Vocabulary
                }
                Some("statemachine") => {
                    machines.push(TextBlock {
                        line: n + 1,
                        text: String::new(),
                    });
                    In::Machine
                }
                Some("architecture") => {
                    architecture.push(TextBlock {
                        line: n + 1,
                        text: String::new(),
                    });
                    In::Architecture
                }
                Some("entity") => {
                    entities.push(TextBlock {
                        line: n + 1,
                        text: String::new(),
                    });
                    In::Entity
                }
                _ => In::Other,
            },
            (In::Nothing, false) => In::Nothing,
            (_, true) => In::Nothing,
            (In::Claims, false) => {
                if !t.is_empty() && !t.starts_with('#') {
                    claims.push(ClaimLine {
                        line: n,
                        text: line.to_string(),
                    });
                }
                In::Claims
            }
            (In::Vocabulary, false) => {
                if let Some(block) = vocabulary.last_mut() {
                    block.text.push_str(line);
                    block.text.push('\n');
                }
                In::Vocabulary
            }
            (In::Machine, false) => {
                if let Some(block) = machines.last_mut() {
                    block.text.push_str(line);
                    block.text.push('\n');
                }
                In::Machine
            }
            (In::Architecture, false) => {
                if let Some(block) = architecture.last_mut() {
                    block.text.push_str(line);
                    block.text.push('\n');
                }
                In::Architecture
            }
            (In::Entity, false) => {
                if let Some(block) = entities.last_mut() {
                    block.text.push_str(line);
                    block.text.push('\n');
                }
                In::Entity
            }
            (In::Other, false) => In::Other,
        };
    }
    Blocks {
        claims,
        vocabulary,
        machines,
        architecture,
        entities,
    }
}

/// The line number in a YAML error such as `error: line 2 column 48: ...`.
fn yaml_error_line(summary: &str) -> Option<usize> {
    let rest = summary.split("line ").nth(1)?;
    rest.split(|c: char| !c.is_ascii_digit())
        .next()?
        .parse()
        .ok()
}

/// Parses one file. Files without frontmatter, or with frontmatter that has
/// neither `id` nor `type`, are not nodes and produce nothing.
// spec: REQ-FORMAT-0001
// spec: REQ-FORMAT-0009
pub fn parse_file_text(path: &Path, text: &str) -> (Option<Node>, Vec<Finding>) {
    let Some((yaml, body, consumed)) = split_frontmatter(text) else {
        return (None, Vec::new());
    };
    let fm: Frontmatter = match serde_saphyr::from_str(yaml) {
        Ok(fm) => fm,
        Err(e) => {
            let message = e.to_string();
            let summary = message.lines().next().unwrap_or_default();
            // The error counts lines of the YAML, which starts after the `---` line.
            let line = yaml_error_line(summary).map(|l| l + 1);
            let hint = match line.and_then(|l| text.lines().nth(l - 1)) {
                Some(l) if l.split_once(':').is_some_and(|(_, v)| v.contains(": ")) => {
                    ". A value with `: ` in it needs quotes: put the whole value in \"...\""
                }
                _ => "",
            };
            let f = Finding::warning(
                "W002",
                format!("frontmatter is not valid YAML, file skipped: {summary}{hint}"),
            )
            .at(path, line.or(Some(1)));
            return (None, vec![f]);
        }
    };
    if fm.id.is_none() && fm.ty.is_none() {
        return (None, Vec::new());
    }
    let fm_has_id = fm.id.is_some() && fm.ty.is_none();
    let (Some(id), Some(ty)) = (fm.id.clone(), fm.ty) else {
        // spec: REQ-FORMAT-0010
        let f = if let (true, Some(id)) = (fm_has_id, &fm.id) {
            Finding::warning(
                "W031",
                "frontmatter has an `id` but no `type`, so the file is not a node: add `type:`, or list the file under `ignore:` in the config",
            )
            .node(id)
        } else {
            Finding::error("E003", "frontmatter needs both `id` and `type`")
        };
        return (None, vec![f.at(path, Some(1))]);
    };
    let requirements = if ty == "requirement" {
        parse_requirements(body, consumed)
    } else {
        Vec::new()
    };
    let ty_is_run = ty == "test-run";
    let tasks = if ty == "change" {
        parse_tasks(body, consumed)
    } else {
        Vec::new()
    };
    let Blocks {
        claims,
        vocabulary,
        machines,
        architecture,
        entities,
    } = parse_blocks(body, consumed);
    // A heading that is only the node's own ID is not a title: lists would print the ID twice.
    let title = first_heading(body)
        .filter(|h| h.strip_suffix(':').unwrap_or(h) != id)
        .map(|h| {
            h.strip_prefix(&format!("{id}: "))
                .map_or(h.clone(), str::to_string)
        });
    let node = Node {
        id,
        ty,
        status: fm.status,
        owner: fm.owner,
        approved_by: fm.approved_by,
        approved_on: fm.approved_on,
        version: fm.version,
        date: fm.date,
        decision_makers: fm
            .decision_makers
            .map(OneOrMany::into_vec)
            .unwrap_or_default(),
        severity: fm.severity,
        due: fm.due,
        cost: fm.cost,
        interest: fm.interest,
        likelihood: fm.likelihood,
        impact: fm.impact,
        review: fm.review,
        title,
        front_title: fm.title,
        front_language: fm.language,
        path: path.to_path_buf(),
        aliases: fm.aliases.map(OneOrMany::into_vec).unwrap_or_default(),
        links: fm
            .links
            .into_iter()
            .map(|(k, v)| (k, v.into_vec()))
            .collect(),
        requirements,
        tasks,
        headings: parse_headings(body, consumed),
        claims,
        vocabulary,
        machines,
        architecture,
        entities,
        body_hash: blake3::hash(body.as_bytes()).to_hex().to_string(),
        origin: None,
        // spec: REQ-TESTCASE-0001
        runs: if ty_is_run {
            crate::testruns::rows(body, consumed + 1)
        } else {
            Vec::new()
        },
        fields: [
            ("automation", fm.automation),
            ("priority", fm.priority),
            ("run_by", fm.run_by),
            ("commit", fm.commit),
            ("environment", fm.environment),
        ]
        .into_iter()
        .filter_map(|(k, v)| Some((k.to_string(), v.filter(|v| !v.trim().is_empty())?)))
        .collect(),
    };
    (Some(node), Vec::new())
}

#[cfg(test)]
mod tests {

    #[test]
    fn headings_of_level_two_and_three_outside_code_are_kept_with_their_lines() {
        let body = "# T\n\n## Context\n\n```\n## Not a heading\n```\n\n### Detail ##\n#### Deep\n##NoSpace\n";
        let h = parse_headings(body, 4);
        let seen: Vec<_> = h
            .iter()
            .map(|h| (h.level, h.text.as_str(), h.line))
            .collect();
        assert_eq!(seen, [(2, "Context", 7), (3, "Detail", 13)]);
    }
    use super::*;

    // verifies: REQ-FORMAT-0009.S1
    #[test]
    fn frontmatter_with_an_unquoted_colon_is_reported_at_its_line_with_a_hint() {
        let text = "---\nid: ADR-1\ntitle: Erasure (Art. 17): a directory\ntype: adr\n---\n# X\n";
        let (node, findings) = parse_file_text(Path::new("a.md"), text);
        assert!(node.is_none());
        assert_eq!(findings[0].code, "W002");
        assert_eq!(findings[0].line, Some(3), "{:?}", findings[0]);
        assert!(
            findings[0].message.contains("needs quotes"),
            "{}",
            findings[0].message
        );
    }

    #[test]
    fn a_requirement_keeps_its_statement_and_a_scenario_its_steps() {
        let body = "### Requirement: Stop\nWhen the user presses stop,\nthe player shall pause.\n\n#### Scenario: Pressed {#S1}\n- **GIVEN** a track plays\n- **WHEN** stop is pressed\n* Then it pauses\n\nAnd the clock stops\n";
        let blocks = parse_requirements(body, 0);
        assert_eq!(
            blocks[0].statement,
            "When the user presses stop, the player shall pause."
        );
        assert_eq!(
            blocks[0].scenarios[0].steps,
            ["given", "when", "then", "and"]
        );
        assert_eq!(blocks[0].scenarios[0].anchor.as_deref(), Some("S1"));
    }

    #[test]
    fn each_requirement_and_scenario_has_its_own_text() {
        let body = "### Requirement: A\nThe system SHALL a.\n\n```text\n# not a heading\n```\n\n#### Scenario: One {#S1}\n- **WHEN** x\n##### Note\nkept\n\n#### Scenario: Two\n- **THEN** y\n\n### Requirement: B\nIt SHALL b.\n\n```gherkin\nFeature: B\n  Scenario: Three {#S3}\n    Given a\n      | x |\n\n  @slow\n  Example: Four\n    Then b\n```\n\n## Other\ntext\n";
        let texts = requirement_texts(body);
        assert_eq!(
            texts[0].statement,
            "The system SHALL a.\n\n```text\n# not a heading\n```"
        );
        assert_eq!(texts[0].scenarios[0].text, "- **WHEN** x\n##### Note\nkept");
        assert_eq!(texts[0].scenarios[1].text, "- **THEN** y");
        assert_eq!(texts[1].statement, "It SHALL b.");
        assert_eq!(texts[1].scenarios[0].anchor.as_deref(), Some("S3"));
        assert_eq!(texts[1].scenarios[0].text, "Given a\n  | x |");
        assert_eq!(texts[1].scenarios[1].text, "Then b");
    }

    #[test]
    fn scenarios_in_a_gherkin_fence_count_and_other_fences_do_not() {
        let body = "### Requirement: Login\nThe system SHALL sign in.\n\n```gherkin\nFeature: Login\n  Scenario: Good password {#S1}\n    Given an account\n    When the password is right\n    Then the user is in\n  Scenario Outline: Bad <x>\n    When x\n```\n\n```text\nScenario: not one\n```\n";
        let blocks = parse_requirements(body, 0);
        let names: Vec<_> = blocks[0]
            .scenarios
            .iter()
            .map(|s| s.name.as_str())
            .collect();
        assert_eq!(names, ["Good password", "Bad <x>"]);
        assert_eq!(blocks[0].scenarios[0].anchor.as_deref(), Some("S1"));
        assert_eq!(blocks[0].scenarios[0].steps, ["given", "when", "then"]);
        assert_eq!(blocks[0].scenarios[1].steps, ["when"]);
        assert!(blocks[0].has_normative);
    }

    const GOOD: &str = "---\nid: REQ-AUTH-0001\ntype: requirement\nlinks:\n  decided-by: [ADR-0001]\n  governed-by: STD-GO-001\n---\n### Requirement: Login\nThe system SHALL issue a token.\n\n#### Scenario: Valid\n- **WHEN** a user logs in\n- **THEN** a token is returned\n";

    #[test]
    fn a_byte_order_mark_before_the_frontmatter_is_ignored() {
        let text = format!("\u{feff}{GOOD}");
        let (node, findings) = parse_file_text(Path::new("a.md"), &text);
        assert!(findings.is_empty());
        assert_eq!(node.expect("a node").id, "REQ-AUTH-0001");
    }

    #[test]
    fn parses_node_and_requirements() {
        let (node, findings) = parse_file_text(Path::new("a.md"), GOOD);
        assert!(findings.is_empty());
        let node = node.unwrap();
        assert_eq!(node.id, "REQ-AUTH-0001");
        assert_eq!(node.links["decided-by"], vec!["ADR-0001"]);
        assert_eq!(node.links["governed-by"], vec!["STD-GO-001"]);
        assert_eq!(node.requirements.len(), 1);
        assert!(node.requirements[0].has_normative);
        assert_eq!(node.requirements[0].scenarios[0].name, "Valid");
        assert_eq!(node.requirements[0].scenarios[0].anchor, None);
        assert_eq!(node.requirements[0].line, 8);
        assert_eq!(node.requirements[0].scenarios[0].line, 11);
    }

    #[test]
    fn scenario_anchors_are_split_from_the_name() {
        let body = "### Requirement: A\nIt SHALL.\n#### Scenario: Idle admin  {#S1}\n#### Scenario: Plain\n#### Scenario: Odd {#bad-id}\n#### Scenario: Empty {#}\n";
        let s = &parse_requirements(body, 0)[0].scenarios;
        assert_eq!(s[0].name, "Idle admin");
        assert_eq!(s[0].anchor.as_deref(), Some("S1"));
        assert_eq!(s[1].name, "Plain");
        assert_eq!(s[1].anchor, None);
        assert_eq!(s[2].anchor.as_deref(), Some("bad-id"));
        assert_eq!(s[3].anchor.as_deref(), Some(""));
    }

    // verifies: REQ-FORMAT-0001.S1
    #[test]
    fn ignores_files_without_frontmatter() {
        let (node, findings) = parse_file_text(Path::new("README.md"), "# Title\n");
        assert!(node.is_none() && findings.is_empty());
    }

    // verifies: REQ-FORMAT-0001.S2
    #[test]
    fn ignores_unrelated_frontmatter() {
        let (node, findings) = parse_file_text(Path::new("p.md"), "---\ntitle: Page\n---\nbody\n");
        assert!(node.is_none() && findings.is_empty());
    }

    // verifies: REQ-FORMAT-0001.S3
    #[test]
    fn a_type_without_an_id_is_an_error() {
        let (node, findings) = parse_file_text(Path::new("p.md"), "---\ntype: adr\n---\n");
        assert!(node.is_none());
        assert_eq!(findings[0].code, "E003");
    }

    // verifies: REQ-FORMAT-0010.S2
    #[test]
    fn an_id_without_a_type_is_a_warning_that_says_what_to_do() {
        let (node, findings) = parse_file_text(Path::new("p.md"), "---\nid: REQ-A-1\n---\n");
        assert!(node.is_none());
        assert_eq!(findings[0].code, "W031");
        assert!(findings[0].message.contains("ignore"));
    }

    #[test]
    fn code_fences_hide_headings() {
        let body = "```\n### Requirement: Fake\n```\n### Requirement: Real\nIt MUST work.\n";
        let blocks = parse_requirements(body, 0);
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].name, "Real");
        assert!(blocks[0].has_normative);
    }

    #[test]
    fn must_not_counts_as_normative_but_lowercase_does_not() {
        let blocks = parse_requirements("### Requirement: A\nIt must work.\n", 0);
        assert!(!blocks[0].has_normative);
        let blocks = parse_requirements("### Requirement: A\nIt MUST NOT fail.\n", 0);
        assert!(blocks[0].has_normative);
    }

    #[test]
    fn claims_and_vocabulary_blocks_are_read() {
        let text = "---\nid: REQ-A-1\ntype: requirement\n---\ntext\n\n```claims\n# note\nfor role = admin: x <= 1\n\nmust y\n```\n\n```vocabulary\nx: {type: int}\n```\n\n```rust\n```claims\nnot: read\n```\n";
        let (node, _) = parse_file_text(Path::new("a.md"), text);
        let node = node.unwrap();
        let lines: Vec<(usize, &str)> = node
            .claims
            .iter()
            .map(|c| (c.line, c.text.as_str()))
            .collect();
        assert_eq!(lines, [(9, "for role = admin: x <= 1"), (11, "must y")]);
        assert_eq!(node.vocabulary.len(), 1);
        assert_eq!(node.vocabulary[0].line, 15);
        assert_eq!(node.vocabulary[0].text, "x: {type: int}\n");
    }

    #[test]
    fn span_points_at_the_yaml_and_the_body() {
        let text = "---\nid: A-1\n---\nbody\n";
        let span = frontmatter_span(text).unwrap();
        assert_eq!(&text[span.yaml.clone()], "id: A-1\n");
        assert_eq!(&text[span.body_start..], "body\n");
        assert_eq!(span.lines_before_body, 3);
        assert!(frontmatter_span("no frontmatter\n").is_none());
        assert!(frontmatter_span("---\nnever closed\n").is_none());
    }

    #[test]
    fn titles_come_from_the_first_heading_without_the_id_prefix() {
        let text = "---\nid: ADR-0001\ntype: adr\n---\n```\n# not this\n```\n# ADR-0001: Use Postgres\n\n# Another\n";
        let node = parse_file_text(Path::new("a.md"), text).0.unwrap();
        assert_eq!(node.title.as_deref(), Some("Use Postgres"));
        let plain = parse_file_text(
            Path::new("a.md"),
            "---\nid: ADR-0002\ntype: adr\n---\n# Plain title\n",
        )
        .0
        .unwrap();
        assert_eq!(plain.title.as_deref(), Some("Plain title"));
        let none = parse_file_text(
            Path::new("a.md"),
            "---\nid: ADR-0003\ntype: adr\n---\nno heading\n",
        )
        .0
        .unwrap();
        assert_eq!(none.title, None);
    }

    // verifies: REQ-FORMAT-0001.S4
    #[test]
    fn a_heading_that_is_only_the_id_is_not_a_title() {
        for heading in ["# US-A-0001", "# US-A-0001:"] {
            let text = format!("---\nid: US-A-0001\ntype: user-story\n---\n{heading}\n");
            let node = parse_file_text(Path::new("a.md"), &text).0.unwrap();
            assert_eq!(node.title, None, "{heading}");
        }
        let longer = "---\nid: US-A-0001\ntype: user-story\n---\n# US-A-00011\n";
        let node = parse_file_text(Path::new("a.md"), longer).0.unwrap();
        assert_eq!(node.title.as_deref(), Some("US-A-00011"));
    }

    #[test]
    fn approval_fields_are_read_when_quoted_or_not() {
        let quoted = "---\nid: CHG-1\ntype: change\nstatus: approved\napproved_by: Ann Lee\napproved_on: \"2026-10-28\"\n---\n";
        let node = parse_file_text(Path::new("c.md"), quoted).0.unwrap();
        assert_eq!(node.approved_by.as_deref(), Some("Ann Lee"));
        assert_eq!(node.approved_on.as_deref(), Some("2026-10-28"));
        let bare = quoted.replace("\"2026-10-28\"", "2026-10-28");
        let node = parse_file_text(Path::new("c.md"), &bare).0.unwrap();
        assert_eq!(node.approved_on.as_deref(), Some("2026-10-28"));
    }

    // verifies: REQ-CHANGE-0005.S1
    #[test]
    fn tasks_are_the_checkboxes_under_the_tasks_heading() {
        let body = "# C\n\n- [ ] not a task\n\n## Tasks\n\n#### 1. API\n\n- [x] 1.1 Guard (REQ-POST-0003.S2)\n* [ ] 1.2. Test it, not pre-commit or e2e\n- [X] no number REQ-A-0001 and REQ-A-0001\n- plain bullet\n```\n- [ ] in code\n```\n\n## Impact\n\n- [ ] after\n";
        let tasks = parse_tasks(body, 5);
        assert_eq!(tasks.len(), 3);
        assert!(tasks[0].done && tasks[0].number.as_deref() == Some("1.1"));
        assert_eq!(tasks[0].text, "Guard (REQ-POST-0003.S2)");
        assert_eq!(tasks[0].refs, vec!["REQ-POST-0003.S2"]);
        assert_eq!(tasks[0].line, 5 + 9);
        assert!(!tasks[1].done && tasks[1].number.as_deref() == Some("1.2"));
        assert!(tasks[1].refs.is_empty(), "{:?}", tasks[1].refs);
        assert!(tasks[2].done && tasks[2].number.is_none());
        assert_eq!(tasks[2].refs, vec!["REQ-A-0001"]);
    }
}
