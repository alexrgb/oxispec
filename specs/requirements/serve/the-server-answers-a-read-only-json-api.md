---
id: REQ-SERVE-0005
type: requirement
status: accepted
date: 2026-12-12
---
### Requirement: The server answers a read-only JSON API
The system SHALL answer `GET` requests under `/api/v1/` with JSON for the tree of nodes, one node with what links to it, its text, and the code and tests that implement and verify it, a search by the engine of `oxispec search`, and the status of the project, give each the answer of the matching tool of the protocol, and accept no other method.

#### Scenario: Reading the project {#S1}
- **WHEN** a client with a full token asks for the tree, a node, a search with a type and a limit, and the structure
- **THEN** the tree lists every node with its type, title, status and path, the node comes with its incoming links and text, the search has hits with the matched section, and the structure has the counts of the project

#### Scenario: Bad requests {#S2}
- **WHEN** a client asks for a node that does not exist, for a search with no words or a limit that is not a number, for a route that does not exist, and sends a `POST`
- **THEN** the first and third get 404, the second 400 with the reason, and the `POST` gets 405 with `Allow: GET`
