---
id: REQ-WEB-0019
type: requirement
status: accepted
date: 2026-12-13
---
### Requirement: A page can be printed or saved as PDF
The system SHALL have on the page of a document a button that opens the print view of that document and the print dialog of the browser, and in the print view a list to choose what to print and a button for the print dialog, SHALL hide the menu, the search, the header and these controls when printing, set the margins, the type and the colours of the page from tokens that a theme can change, put each document on a page of its own after the cover and the contents, and print in a light theme.

#### Scenario: The buttons {#S1}
- **WHEN** a page of a document and the print view are shown
- **THEN** the page has a button that goes to the print view of that document and asks for the print dialog, and the print view has a list with the whole project, each type, each functionality and that document, that goes to the print view of the choice, and a button for the print dialog

#### Scenario: The printed page {#S2}
- **WHEN** the styles of the app are read
- **THEN** the print rules hide the header, the menu, the search and the controls, start each document on a new page, take the margin, the size and the font of the page from tokens, and the tokens are in the base layer where a theme can change them, and no value is written in them

#### Scenario: A light page {#S3}
- **WHEN** a dark theme is chosen and the print view is open
- **THEN** the view is drawn in a light theme, and a light theme that is chosen stays
