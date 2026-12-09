---
id: REQ-TESTCASE-0002
type: requirement
status: accepted
date: 2026-12-09
links:
  decided-by:
    - ADR-0008
---
### Requirement: A test case that verifies nothing, or is run otherwise than it says, warns
The system SHALL warn when a test case that is not retired verifies nothing (W034) or has an `automation` that is not manual, automated or planned (W037), and, when it reads the tests in code, when a test case marked `automated` is named by no test in code (W035) or one marked `manual` is named by one (W036). These warnings SHALL NOT make `coverage` fail.

#### Scenario: Verifies nothing {#S1}
- **WHEN** a test case has no `verifies` link, and another one with no link is `retired`
- **THEN** `check` reports W034 for the first only, and exits with 0

#### Scenario: An unknown automation {#S2}
- **WHEN** a test case has `automation: sometimes`
- **THEN** `check` reports W037

#### Scenario: Automation against the tests in code {#S3}
- **WHEN** a test case marked `automated` is named by no test, and one marked `manual` is named by `// verifies: TC-CART-0001` in code
- **THEN** `coverage` reports W035 for the first and W036 for the second, and exits with 0
