---
id: REQ-TESTCASE-0004
type: requirement
status: accepted
date: 2026-12-09
links:
  decided-by:
    - ADR-0008
---
### Requirement: A plan lists its test cases with their states
The system SHALL take as the test cases of a test plan those that verify what it covers and those it covers by name, leaving out retired ones, and `oxispec test-plan` SHALL list them by what they verify with their states, count them as passed, failed, blocked and not run, and list the runs that carry out the plan.

#### Scenario: A plan carried out in part {#S1}
- **WHEN** a plan covers a story that three test cases verify, one recorded as passed in a run of the plan, one blocked and one not run
- **THEN** `test-plan TP-0001` lists the three under the story with their states, says `1 passed, 0 failed, 1 blocked, 1 not run`, and lists the run
