---
id: REQ-TYPES-0002
type: requirement
status: accepted
date: 2026-11-29
links:
  decided-by:
    - ADR-0006
---
### Requirement: A neutral link kind exists and an unknown kind is reported once
The system SHALL know the link kind `relates-to`, and SHALL report an unknown link kind once for the project, at the first node that uses it, with the number of nodes that use it, and not once for every node.

#### Scenario: relates-to {#S1}
- **WHEN** a node links to another with `relates-to`
- **THEN** `check` reports no W004

#### Scenario: A kind used by many nodes {#S2}
- **WHEN** three nodes use the unknown link kind `frobnicates`
- **THEN** exactly one W004 is reported, and it names the kind and says that three nodes use it
