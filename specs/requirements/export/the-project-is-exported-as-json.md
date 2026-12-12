---
id: REQ-EXPORT-0001
type: requirement
status: accepted
date: 2026-12-12
---
### Requirement: The project is exported as JSON
The system SHALL write the nodes of the project as one JSON document with a `schema_version`, and give each node its ID, type, title, status, path, the other fields of its front matter, its links, the nodes that link to it, its text, and for a node with requirements the requirements and scenarios each on its own.

#### Scenario: The whole project {#S1}
- **WHEN** `export --format json` is run in a project with requirements, a decision and a link between them
- **THEN** the document has every node ordered by ID, each with its type, title, status, path, `links` and `incoming`, and the front matter fields the node has besides those

#### Scenario: Text and requirements {#S2}
- **WHEN** a node is a requirement with scenarios
- **THEN** its `text` is the file without the front matter, and its `blocks` are the ones of `read --json`, each requirement and each scenario on its own; a node with no requirements has no blocks
