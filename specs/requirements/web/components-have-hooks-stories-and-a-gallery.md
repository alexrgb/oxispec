---
id: REQ-WEB-0003
type: requirement
status: accepted
date: 2026-12-12
---
### Requirement: Components have hooks, stories and a gallery
The system SHALL give each component of the web app a `data-ui` hook that does not change with how it is built, a `data-variant` and `data-state` where they apply, and a story that shows it in each of its states, and SHALL show every story and every token on a gallery page that needs no tooling beyond the app.

#### Scenario: Hooks {#S1}
- **WHEN** each component is rendered in each variant and state
- **THEN** its root has the `data-ui` of its name, and `data-variant` and `data-state` that tell which variant and state it is in

#### Scenario: The gallery {#S2}
- **WHEN** the gallery page is rendered
- **THEN** it has every story of every component and a table of every token with its value and its purpose, and a component with no story is a failure of the tests
