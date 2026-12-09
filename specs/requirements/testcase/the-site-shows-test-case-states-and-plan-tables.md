---
id: REQ-TESTCASE-0007
type: requirement
status: accepted
date: 2026-12-09
links:
  decided-by:
    - ADR-0008
---
### Requirement: The site shows the states of test cases and the table of a plan
The system SHALL show on the site page of a test case its state, with the run it comes from when it comes from a run by hand, and on the page of a test plan a table of its test cases by what they verify, each with how it is run and its state, with counts of passed, failed, blocked and not run; a site built from the working tree SHALL read the tests in code and the imported results, and one built from a revision the runs only.

#### Scenario: A plan's page {#S1}
- **WHEN** a plan covers a story that a test case recorded as passed in a run and an automated test case not run verify, and `site` is built
- **THEN** the plan's page has a table with both under the story with `passed` and `not run`, and the page of the first says `state: passed (run RUN-…)`
