---
id: REQ-TESTCASE-0003
type: requirement
status: accepted
date: 2026-12-09
links:
  decided-by:
    - ADR-0008
---
### Requirement: A test case has a state, and it passes to what it verifies
The system SHALL give a test case the state `passed`, `failed` or `not run` from the imported results of the tests in code that name it, failed when any of them failed; SHALL pass that state on to the nodes and scenarios the test case verifies, so that `coverage --require-pass` counts them as passing or failing by it; and SHALL show the state in `trace` of the test case and of what it verifies.

#### Scenario: Passed {#S1}
- **WHEN** a story is verified only by a test case, a test in code names the test case, and its imported result passed
- **THEN** `coverage --require-pass` counts the story as passing and exits with 0, and `trace` of the story lists the test case as `passed`

#### Scenario: Failed {#S2}
- **WHEN** the same result failed
- **THEN** `coverage --require-pass` lists the story as failing and exits with 1, and `trace` of the test case says `state: failed`

#### Scenario: Not run {#S3}
- **WHEN** no result was imported for the test that names the test case, or no test names it
- **THEN** `trace` of the test case says `state: not run`, and the story is not counted as passing
