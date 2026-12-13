---
id: REQ-WEB-0009
type: requirement
status: accepted
date: 2026-12-13
---
### Requirement: The app takes its token from the address and lists the themes of the project
The system SHALL have the web app take the token that is after `#` in its address, keep it for the tab, and take it out of the address, and SHALL list the themes of the project in the menu with the shipped ones, show the one the reader chose, and keep the shipped themes when the server lists none.

#### Scenario: The token {#S1}
- **WHEN** the app is opened with `#token=` and a token, reloaded without it, and opened with something else after `#`
- **THEN** the token is kept for the tab and is no longer in the address, the reload still has it, and something that is not a token is not kept

#### Scenario: The themes {#S2}
- **WHEN** the server lists themes, one of them with the name of a shipped theme and some with a bad name, mode or address, and a reader chooses one of them, and when the list cannot be had
- **THEN** the menu has the shipped themes and the good ones of the project, a project theme replaces a shipped one of its name, the choice is kept and shown, and with no list there are the shipped themes
