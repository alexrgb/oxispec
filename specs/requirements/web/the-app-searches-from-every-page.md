---
id: REQ-WEB-0013
type: requirement
status: accepted
date: 2026-12-13
---
### Requirement: The app searches from every page
The system SHALL have on every page of the web app a box that searches the documents with the search of the API, show the hits at `#/search?q=WORDS` with each one's type, status, title, section, path and line, the matched words marked and a link to the page of the document, narrow them by type and by status with links, and say in words when there are no words, no hits, a token the server refuses, or a server that cannot be reached.

#### Scenario: The hits {#S1}
- **WHEN** words are searched, and then a type and a status are chosen
- **THEN** the address has the words, the type and the status, each hit has its type and status as tags, its title as a link to its page, its section and its path with the line, and the matched words marked, a hit for some of the words is said to be partial, a hit that is not a node has no link, and the links of the filters keep the words and the other filter

#### Scenario: Nothing to show {#S2}
- **WHEN** the search has no words, finds nothing, is refused with 401, or fails
- **THEN** the page says which of these it is, in words, with no hits in it
