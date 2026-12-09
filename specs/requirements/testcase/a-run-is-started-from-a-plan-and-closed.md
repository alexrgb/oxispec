---
id: REQ-TESTRUN-0003
type: requirement
status: accepted
date: 2026-12-09
links:
  decided-by:
    - ADR-0008
---
### Requirement: A run is started from a plan, and once done it is closed
The system SHALL write a run with `test-run start`, with `run_by` from `--by` or git `user.name`, the date, the commit, an optional environment and plan (`runs` link), and a row for each test case to run: those that verify what the plan covers or that it covers by name, or with no plan every test case, leaving out those marked `automated` and those retired; and SHALL refuse to record into a run that `test-run done` closed.

#### Scenario: Started from a plan {#S1}
- **WHEN** a plan covers a story that two test cases verify, one of them `automated`, and `test-run start --plan TP-0001` is run
- **THEN** the run is `RUN-<date>-01` with `status: running`, `runs: [TP-0001]` and one row, for the manual test case

#### Scenario: Done is closed {#S2}
- **WHEN** `test-run done` is run and then `test-run record` on the same run
- **THEN** the run has `status: done` and the record is refused
