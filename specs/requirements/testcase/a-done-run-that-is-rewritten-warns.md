---
id: REQ-TESTRUN-0004
type: requirement
status: accepted
date: 2026-12-09
links:
  decided-by:
    - ADR-0008
---
### Requirement: A done run that is rewritten warns
The system SHALL report W038 in `diff` and `ci` when a run that was `done` in the base revision has rows that differ in the revision compared with it.

#### Scenario: A result changed after the run was done {#S1}
- **WHEN** a done run is committed and a row's result is then changed
- **THEN** `diff` against that commit reports W038 for the run
