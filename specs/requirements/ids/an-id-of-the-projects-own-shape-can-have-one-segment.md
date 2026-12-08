---
id: REQ-IDS-0004
type: requirement
status: accepted
date: 2026-11-30
links:
  decided-by:
    - ADR-0006
---
### Requirement: An ID of the project's own shape can be a node ID or an alias
The system SHALL accept as the ID or an alias of a node a string that matches a pattern of `ids:` in the config even when it has a single segment (`T06`, `LLM08`), SHALL resolve a link to such a node as a link to a node, SHALL read such an ID in an annotation in code, and SHALL leave the rule for IDs that match no pattern as it is.

#### Scenario: A node with a one-segment ID {#S1}
- **WHEN** `ids: { THREAT: 'T[0-9]+' }` is in the config and a node has the ID `T06`
- **THEN** `check` reports no E005, and without that pattern it reports E005

#### Scenario: A link to it and an alias for it {#S2}
- **WHEN** a test case links to `T06` with `verifies`, and another node has the alias `LLM08` that matches a pattern
- **THEN** the link is not dangling, `trace T06` lists the test case, and the alias is accepted

#### Scenario: A one-segment ID at an earlier revision {#S3}
- **WHEN** a project with a node `T06` and its pattern in `ids:` is committed and compared with that commit without a change
- **THEN** no finding is reported as new or fixed, since the revision is read with the `ids:` and `external:` the project has now

#### Scenario: An annotation in code that names a one-segment ID {#S4}
- **WHEN** `ids:` has the pattern `T[0-9]+`, a node has the ID `T06`, and code has `// spec: T06` and `// verifies: T06`
- **THEN** `trace T06` lists both lines, and without the pattern neither is read as an annotation
