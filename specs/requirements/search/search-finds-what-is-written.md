---
id: REQ-SEARCH-0001
type: requirement
status: accepted
date: 2026-11-06
---
### Requirement: Search finds what is written
The system SHALL find the nodes that hold every word asked for in their text, title or ID, put after them the nodes that hold some of the words, marked as partial, rank a title match above a text match, search the `title:` of the frontmatter, the names of requirements and the parts of names written as one word in code, show a snippet with the matched words marked, and narrow the results by type and status.

#### Scenario: Words {#S1}
- **WHEN** a query names words of a node's text, a decision's title, and a node ID
- **THEN** each is found, a word that matches nothing finds nothing, and a stray quote does not break the query

#### Scenario: Ranking {#S2}
- **WHEN** one node has the word in its title and another only in its text
- **THEN** the title match comes first with the higher score

#### Scenario: Snippets {#S3}
- **WHEN** a word is found in the text
- **THEN** the snippet is one line with the matched word marked, and the only text in `**` is a matched word: bold in the document is shown plain

#### Scenario: Filters {#S4}
- **WHEN** the query names a type, a status or both
- **THEN** only the nodes of that type and status are returned

#### Scenario: Some of the words {#S5}
- **WHEN** fewer nodes than the limit hold every word asked for
- **THEN** nodes that hold some of the words follow them, marked as partial and ranked by how well they match, the limit counts both, and a node that holds none is not returned

#### Scenario: Other titles {#S6}
- **WHEN** a node has a `title:` in its frontmatter, or is a requirement with a name
- **THEN** words of that title or name find it, and a node with no heading is shown under its title or the name of its first requirement

#### Scenario: Names from code {#S7}
- **WHEN** a text holds a name such as `refundPayment` or `HTTPServer`
- **THEN** the name is found whole, and each of its parts is found as a word
