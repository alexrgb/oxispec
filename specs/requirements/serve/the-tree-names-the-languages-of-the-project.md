---
id: REQ-SERVE-0008
type: requirement
status: accepted
date: 2026-12-13
---
### Requirement: The tree names the languages of the project
The system SHALL add to the answer of `/api/v1/tree` the `languages` of the project: the codes it lists for its documents and for its queries, each once, in that order, so that a client can offer what the project reads and writes in. A token limited to some types gets them as well, since they say nothing about a node.

#### Scenario: The languages {#S1}
- **WHEN** a project lists `en` and `de` for its documents and `de` and `ja` for its queries, and a client asks for the tree with a full token and with a token limited to one type
- **THEN** both answers have `languages` as `en`, `de`, `ja`, and a project that lists nothing has `en` alone
