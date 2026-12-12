---
id: REQ-EXPORT-0002
type: requirement
status: accepted
date: 2026-12-12
---
### Requirement: The export takes what is asked for
The system SHALL export the nodes named by ID, the nodes of one type, or the requirements of one functionality, narrowed by each choice given, and the whole project when none is given, and SHALL refuse a choice that selects nothing.

#### Scenario: A choice {#S1}
- **WHEN** `export` is run with node IDs, with `--type`, with `--functionality`, and with a type and a functionality together
- **THEN** each document has only the nodes asked for, in the order of their IDs, and a node asked for by an alias is exported under its own ID

#### Scenario: A choice that selects nothing {#S2}
- **WHEN** `export` is run with an ID no node has, a type no node has, a functionality no requirement has, or a format other than `json`
- **THEN** it fails with a message that names what was asked for, writes no document, and for a functionality names the functionalities there are
