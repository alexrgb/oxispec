---
id: REQ-WEB-0012
type: requirement
status: accepted
date: 2026-12-13
---
### Requirement: A page shows where it is and what is next
The system SHALL show on the page of a document the path to it, and the previous and the next document of its type in the order of the menu, and SHALL say that a document is not there, with the menu still shown, when the API has none by that ID for the token, and SHALL show a document the token may not read as text and not as a link.

#### Scenario: Previous and next {#S1}
- **WHEN** the page of the first, a middle and the last document of a type is open, and that of the only document of its type
- **THEN** the path is Home, the type and the ID, the first has a next and no previous, the middle has both, the last has a previous and no next, and the only one has neither

#### Scenario: Not there {#S2}
- **WHEN** the address names a document that the API does not have for the token, and a document that has an incoming link from one the token may not read
- **THEN** the first says that the document is not here or may not be read, with the menu around it, and the second shows the restricted link as text with no address
