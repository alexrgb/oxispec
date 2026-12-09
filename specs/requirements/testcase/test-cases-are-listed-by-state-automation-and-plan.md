---
id: REQ-TESTCASE-0006
type: requirement
status: accepted
date: 2026-12-09
links:
  decided-by:
    - ADR-0008
---
### Requirement: Test cases are listed by state, automation and plan
The system SHALL list test cases with `oxispec test-case list`, each with its state, how it is run and what it verifies, keep only those in a state with `--state passed|failed|blocked|not-run`, those run one way with `--automation manual|automated|planned` and those of a plan with `--plan`, refuse a value it does not know, and give the list as JSON with `--json`.

#### Scenario: Filtered {#S1}
- **WHEN** a project has a manual test case that passed and an automated one that has not run, and `test-case list --state not-run --automation automated` is run
- **THEN** only the automated one is listed, with `not run` and `automated`

#### Scenario: A state it does not know {#S2}
- **WHEN** `test-case list --state bogus` is run
- **THEN** it exits with an error that names the states
