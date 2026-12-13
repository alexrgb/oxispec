---
id: REQ-WEB-0021
type: requirement
status: accepted
date: 2026-12-13
---
### Requirement: The design system is listed for programs
The system SHALL write, with each build of the app, the file `design/tokens.json`: every token of the design system with its name, its layer (`basic` or `semantic`), its default value and the line that says what it is for, in the order of `tokens.css`, and each shipped theme with its mode and the values it sets, so that a program that makes or checks a theme works from the same list as the app and does not keep a copy of its own.

#### Scenario: The list {#S1}
- **WHEN** the app is built
- **THEN** `design/tokens.json` has every token of `tokens.css` with its layer, value and purpose, and the light and the dark theme with the values they set, and two builds give the same file
