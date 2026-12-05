---
id: REQ-IDS-0005
type: requirement
status: accepted
date: 2026-11-30
links:
  decided-by:
    - ADR-0006
---
### Requirement: An ID shape can require a node
The system SHALL accept for an entry of `ids:` either a pattern or a pattern with `node: true`, and SHALL report a link, a test annotation or a `trace` of an ID of a `node: true` shape that no node has as a dangling reference, where an ID of a plain shape stays a known reference.

#### Scenario: A link to a node that does not exist {#S1}
- **WHEN** `ids: { THREAT: { pattern: 'T[0-9]{2}', node: true } }` is in the config, a node `T06` exists and a test case links to `T06` and to `T99`
- **THEN** `check` reports E002 for `T99` only

#### Scenario: A plain shape is unchanged {#S2}
- **WHEN** the entry is the pattern alone, as `TC: 'TC-[A-Z]+-[0-9]+'`
- **THEN** a link to an ID of that shape with no node is not dangling

#### Scenario: A misspelled key {#S3}
- **WHEN** an entry of `ids:` has a key other than `pattern` and `node`, as `nodes: true`
- **THEN** oxispec stops and names the key
