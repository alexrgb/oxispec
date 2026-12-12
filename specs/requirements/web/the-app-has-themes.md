---
id: REQ-WEB-0002
type: requirement
status: accepted
date: 2026-12-12
---
### Requirement: The web app has themes
The system SHALL ship a light theme and a dark theme as CSS files that set tokens, show the app in the theme the reader chose, follow the setting of the system until the reader chooses, and keep the choice in the browser.

#### Scenario: Every theme is whole {#S1}
- **WHEN** a shipped theme is read
- **THEN** it sets every token the app requires, under the selector of its own name, and it has a name and a mode (light or dark)

#### Scenario: The reader's choice {#S2}
- **WHEN** the reader has chosen no theme, then follows the system setting, then chooses one, then comes back
- **THEN** the first shows the theme of the system setting, and the choice is kept in the browser and shown on the next visit, and a stored name that is no theme is ignored
