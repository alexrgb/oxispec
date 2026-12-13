---
id: REQ-WEB-0014
type: requirement
status: accepted
date: 2026-12-13
---
### Requirement: Matched words are marked without HTML
The system SHALL show a snippet of the search with the words between `**` as marked elements and all the rest as text, so that nothing in a document is read as HTML.

#### Scenario: A snippet {#S1}
- **WHEN** a snippet has two matched words, and another has an element, a script and a `**` that has no pair
- **THEN** the first has two marked elements around the words and the text between them as it is, and the second shows the element and the script as text, with no marked element made from them, and the lone `**` as text
