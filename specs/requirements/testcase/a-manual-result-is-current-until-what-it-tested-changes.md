---
id: REQ-TESTRUN-0002
type: requirement
status: accepted
date: 2026-12-09
links:
  decided-by:
    - ADR-0008
---
### Requirement: A manual result is current until what it tested changes
The system SHALL record the result of a test case in a run with `test-run record` together with a hash of the text of the test case and of the nodes it verifies; SHALL give a test case that is not marked `automated` the state of its latest current result in a run, `passed`, `failed` or `blocked`, and pass it on to what it verifies as a result from code is; SHALL treat a result whose hash no longer matches, or that has none, as not current; and SHALL ask for a note when the result is blocked.

#### Scenario: Recorded and passed on {#S1}
- **WHEN** a test case is recorded as passed in a run and no test results are imported
- **THEN** `trace` of the test case says `state: passed` with the run, and `coverage --require-pass` counts the story it verifies as passing

#### Scenario: Blocked needs a reason {#S2}
- **WHEN** `test-run record RUN TC blocked` is run without `--note`, and then with one
- **THEN** the first writes nothing and says why, and the second makes the state `blocked` with the note

#### Scenario: A change makes it old {#S3}
- **WHEN** the text of the test case changes after its result was recorded
- **THEN** its state is `not run`, and `trace` says that the result in the run is old
