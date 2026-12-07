---
id: REQ-TYPES-0001
type: requirement
status: accepted
date: 2026-11-29
links:
  decided-by:
    - ADR-0006
---
### Requirement: The kinds of document a product team writes are node types
The system SHALL know the node types `user-story`, `use-case`, `business-rule`, `open-question`, `threat`, `epic` and `statement`, SHALL report no warning for a node of one of them, SHALL give each a format profile whose sections are all optional, and SHALL name every type it knows in the help of `new` and in `formats list`, so that a type with no command or profile is not taken for one it does not know.

#### Scenario: A node of a new type {#S1}
- **WHEN** a node has `type: user-story` and no other problem
- **THEN** `check` reports no W001

#### Scenario: A profile for each {#S2}
- **WHEN** `oxispec formats list` runs
- **THEN** it lists a profile for each of the seven types, and none of them requires a section

#### Scenario: Every type is named {#S3}
- **WHEN** `oxispec new --help` and `oxispec formats list` run
- **THEN** the help of `new` names every known type, `test-case` among them, and says how to write a node of a type with no command; `formats list` names the known types that have no profile, in its text and as `types_without_profile` in JSON
