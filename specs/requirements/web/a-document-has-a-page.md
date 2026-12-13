---
id: REQ-WEB-0011
type: requirement
status: accepted
date: 2026-12-13
---
### Requirement: A document has a page
The system SHALL show the page of one document at `#/node/ID` with its title, type, status and path, its text without the front matter as formatted text, the documents it links to and those that link to it as links to their pages, and for a requirement the code that implements it and the tests that verify it, and SHALL show the text without running anything that the text holds.

#### Scenario: The page {#S1}
- **WHEN** the page of a requirement with a link, an incoming link, an implementing function and a test is open
- **THEN** it has the title, the type and the status as tags, the path, the text with a heading, a list and a table formatted and no front matter, the linked documents as links to their pages, and the code and the test with their path and line

#### Scenario: Text that is not trusted {#S2}
- **WHEN** the text of a document has a script element, a link to `javascript:`, an image with an `onerror`, and raw HTML
- **THEN** the page shows the raw HTML as text, has no script element or event attribute from the text, and a link with an address that runs script has no address
