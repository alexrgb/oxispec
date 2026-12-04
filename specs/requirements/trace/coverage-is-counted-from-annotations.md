---
id: REQ-TRACE-0002
type: requirement
status: accepted
date: 2026-11-06
---
### Requirement: Coverage is counted from annotations
The system SHALL count the requirements that code implements and the scenarios that a test verifies, list the scenarios no test names, and report a reference to a node or scenario that does not exist as an error with its place.

#### Scenario: Counts {#S1}
- **WHEN** one of two scenarios is verified and the requirement is implemented
- **THEN** one requirement is implemented, one of two scenarios is verified and the other is listed

#### Scenario: References to nothing {#S2}
- **WHEN** code refers to a node that does not exist, and to a scenario that does not exist
- **THEN** E014 and E015 are reported with the line

#### Scenario: A status filter ignores case {#S3}
- **WHEN** `coverage --status Accepted` is run and the requirements say `accepted`
- **THEN** those requirements are counted

#### Scenario: A status nobody has is said {#S4}
- **WHEN** `coverage --status` names a status that no requirement, user story, use case, business rule or statement has
- **THEN** a warning on stderr names the statuses in use
