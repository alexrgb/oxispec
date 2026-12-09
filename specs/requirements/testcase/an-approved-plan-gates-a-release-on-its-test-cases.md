---
id: REQ-TESTCASE-0005
type: requirement
status: accepted
date: 2026-12-09
links:
  decided-by:
    - ADR-0008
---
### Requirement: An approved plan gates a release on its test cases
The system SHALL add the release gate `test-cases-run` when the project has an approved test plan, which passes when every test case of an approved plan is passed or blocked with a note, and fails the release otherwise, naming each other test case with its state; `test_cases.gate: warn` in the config SHALL make it a warning.

#### Scenario: A test case not run stops the release {#S1}
- **WHEN** a plan is approved and one of its test cases has not run
- **THEN** `release check` fails `test-cases-run` with that test case and `not run`, and exits 1

#### Scenario: Only a warning when the config says so {#S2}
- **WHEN** the same project sets `test_cases: {gate: warn}`
- **THEN** `release check` warns on `test-cases-run` and the release is ready
