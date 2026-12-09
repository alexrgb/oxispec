---
id: REQ-TESTRUN-0001
type: requirement
status: accepted
date: 2026-12-09
links:
  decided-by:
    - ADR-0008
---
### Requirement: A run by hand is a file that check reads
The system SHALL read a node of type `test-run` with a table whose first column is `Test case` and whose columns `Result`, `Note` and `Hash` give each row, and `check` SHALL report a run with no `run_by` (E043), a status other than running or done (E044), a row that names an ID that is not a test case (E045) and a result other than passed, failed or blocked (E046).

#### Scenario: A run that is right {#S1}
- **WHEN** a run has `run_by`, `status: running` and rows for two test cases, one with a result and one without
- **THEN** `check` reports nothing about it

#### Scenario: A run that is wrong {#S2}
- **WHEN** a run has no `run_by` and a row `| TC-NOPE-0001 | maybe | | |`
- **THEN** `check` reports E043, E045 and E046 at the run's file and the row's line
