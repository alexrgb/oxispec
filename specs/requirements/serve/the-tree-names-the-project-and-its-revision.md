---
id: REQ-SERVE-0009
type: requirement
status: accepted
date: 2026-12-13
---
### Requirement: The tree names the project and its revision
The system SHALL add to the answer of `/api/v1/tree` the `project`: its `name`, which is the name of its folder, and its `revision`, the short ID of the commit it is at, or null when the folder is no repository or has no commit, so that a client can put them on the cover of a printed document.

#### Scenario: The project {#S1}
- **WHEN** a client asks for the tree of a folder that is no repository, and then of one with a commit
- **THEN** the first has the name of the folder and a null revision, and the second has the same name and the short ID of its last commit
