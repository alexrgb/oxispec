---
id: REQ-SERVE-0006
type: requirement
status: accepted
date: 2026-12-12
---
### Requirement: The API follows the same access rules
The system SHALL answer the JSON API only with a valid bearer token, check it before it looks at the route, write each request to the audit log without the words searched, and hold a token limited to some types to what it may read: it sees only nodes of those types in the tree and in search, gets 404 for any other node and for the structure, and sees a link to a node it may not read as redacted.

#### Scenario: The token {#S1}
- **WHEN** a client with no token, a wrong token and a revoked token ask for a route, and one with a good token does
- **THEN** the first three get 401, also for a route that does not exist, and the audit log has an entry for each request with the route, the node and the outcome, and no search words

#### Scenario: A limited token {#S2}
- **WHEN** a token limited to `adr` asks for the tree, for a requirement, for the ADR that a requirement links to, for a search, and for the structure
- **THEN** the tree and the search hold only decisions, the requirement and the structure answer 404 as if they did not exist, the link to the requirement shows as redacted, and no answer has a count that shows what is hidden
