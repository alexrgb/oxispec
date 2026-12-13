---
id: REQ-WEB-0016
type: requirement
status: accepted
date: 2026-12-13
---
### Requirement: The home page gives an overview
The system SHALL show on the home page how many documents the project has, how much of it is implemented and verified when the structure says so, and a link to the structure, and SHALL have in the menu a link to the structure that is marked when the structure is open.

#### Scenario: The overview {#S1}
- **WHEN** the home page is open with a structure that has areas, and without one
- **THEN** the first says how many documents, requirements and scenarios there are with the percent implemented and verified, and links to `#/structure`, the second says the number of documents and links to it as well, and the menu has the link in both, marked as the current page on the structure page
