---
id: REQ-TRACE-0010
type: requirement
status: accepted
date: 2026-11-30
links:
  decided-by:
    - ADR-0006
---
### Requirement: A node that verifies another covers it
The system SHALL count a node of the type `user-story`, `use-case`, `business-rule` or `statement` as verified when a node links to it with `verifies`, SHALL list such nodes that nothing verifies, SHALL show the verifying node in `trace` of the covered one, and SHALL print `n/a` instead of 100% when there is nothing to measure.

#### Scenario: A test case verifies a user story {#S1}
- **WHEN** a `test-case` node has `links: {verifies: [US-A-0001]}` and the user story US-A-0001 has no other test
- **THEN** `coverage` counts the story as verified, and `trace US-A-0001` lists the test case under "verified by"

#### Scenario: A story nothing verifies {#S2}
- **WHEN** a user story has no verifying node
- **THEN** `coverage` lists it under "nodes nothing verifies" and `--fail-under 100` exits with 1

#### Scenario: Nothing to measure {#S3}
- **WHEN** the project has no requirement and no scenario
- **THEN** `coverage` prints `n/a` for requirements and scenarios, not 100%

#### Scenario: The verifying node is named in JSON {#S4}
- **WHEN** `trace --json` is run on a story that a test-case node verifies
- **THEN** the entry under `verified_by` carries the ID of that node in `node`, next to its path and line

#### Scenario: A range of IDs in one link {#S5}
- **WHEN** a test case links `verifies: US-A-0001..0003` and the three stories exist
- **THEN** `coverage` counts each of them as verified and `trace US-A-0002` lists the test case
