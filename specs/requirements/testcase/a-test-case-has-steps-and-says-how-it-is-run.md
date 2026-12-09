---
id: REQ-TESTCASE-0001
type: requirement
status: accepted
date: 2026-12-09
links:
  decided-by:
    - ADR-0008
---
### Requirement: A test case has steps and says how it is run
The system SHALL offer a profile `steps` for test cases with the sections Preconditions, Steps, Expected result and Test data, none required, and the statuses draft, ready and retired; SHALL read `automation` and `priority` from the front matter of a test case; and SHALL write a test case with `new test-case`, linked with `verifies` to the nodes given, with an ID in the domain of the first of them.

#### Scenario: A new test case {#S1}
- **WHEN** `oxispec new test-case "Remove an item" --verifies US-CART-0003 --priority high` is run
- **THEN** it writes `TC-CART-0001` under `test-cases/` with `type: test-case`, `status: draft`, `automation: manual`, `priority: high`, a `verifies` link to `US-CART-0003` and the four sections, and `check` reports nothing about it

#### Scenario: What it refuses {#S2}
- **WHEN** `--verifies` names a node that does not exist, or `--automation` is not manual, automated or planned
- **THEN** it writes nothing and says why

#### Scenario: The profile {#S3}
- **WHEN** `formats list` is run, and a test case is written with `--format steps`
- **THEN** the profile `steps` is listed for `test-case`, and the test case has its four sections

#### Scenario: A priority that is a number {#S4}
- **WHEN** a test case has `priority: 1`
- **THEN** the front matter is read and `show` gives the priority as `1`
