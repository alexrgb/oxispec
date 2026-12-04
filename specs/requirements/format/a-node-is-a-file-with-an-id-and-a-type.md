---
id: REQ-FORMAT-0001
type: requirement
status: accepted
date: 2026-11-05
links:
  decided-by:
    - ADR-0001
---
### Requirement: A node is a file with an id and a type
The system SHALL read a markdown file as a node when its front matter has both `id` and `type`, SHALL ignore a markdown file whose front matter has neither, and SHALL report a file that has only one of them: an error when the `id` is missing, a warning when the `type` is missing.

#### Scenario: A file without front matter is not a node {#S1}
- **WHEN** a markdown file such as a README has no front matter
- **THEN** it is not a node and no finding is reported

#### Scenario: Front matter without id and type is not a node {#S2}
- **WHEN** a file has front matter with other keys only
- **THEN** it is not a node and no finding is reported

#### Scenario: Only one of id and type {#S3}
- **WHEN** a file has a `type` but no `id`
- **THEN** the file is not a node and the finding E003 is reported

#### Scenario: A heading that is only the ID {#S4}
- **WHEN** the first heading of a node is its own ID and nothing else, with or without a colon
- **THEN** the node has no title, so that lists do not print the ID twice
