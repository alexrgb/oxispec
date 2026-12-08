---
id: REQ-TYPES-0003
type: requirement
status: accepted
date: 2026-12-09
links:
  decided-by:
    - ADR-0006
---
### Requirement: A project declares types of its own
The system SHALL read `types:` in the config, where a project declares node types by name with an optional description, statuses and fields; SHALL NOT report a node of a declared type as an unknown type; SHALL warn when such a node has no status or one the type does not list, or lacks a field the type lists; and SHALL reject a declaration whose name is not valid or is a built-in type.

#### Scenario: A declared type is known {#S1}
- **WHEN** the config declares `customer-journey` under `types:` and a node has that type
- **THEN** `check` reports no W001 for it, and without the declaration it reports W001

#### Scenario: Statuses and fields are warnings {#S2}
- **WHEN** the type lists the statuses `draft` and `mapped` and the field `owner`, and a node of it has the status `wip` and no owner
- **THEN** `check` reports W032 and W033 as warnings and exits with 0

#### Scenario: A declaration that is not valid {#S3}
- **WHEN** `types:` has an entry named `Bad_Name`, or one named after a built-in type such as `epic`
- **THEN** `check` reports E031 at the config for each

#### Scenario: Other parts of the config may name a declared type {#S4}
- **WHEN** a compliance rule is for a declared type
- **THEN** the rule is accepted, and `formats list` lists the declared type with its statuses and fields

#### Scenario: A revision is read with the types of now {#S5}
- **WHEN** a project with a node of a declared type is committed and compared with that commit without a change
- **THEN** `diff` reports no finding as new or fixed
