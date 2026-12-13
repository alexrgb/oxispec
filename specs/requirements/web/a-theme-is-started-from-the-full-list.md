---
id: REQ-WEB-0022
type: requirement
status: accepted
date: 2026-12-13
---
### Requirement: A theme is started from the full list
The system SHALL, for `oxispec web theme init NAME`, make the folder `NAME` in the folder of the project's themes (`web: themes:`, else `design/themes`) with `theme.json`, which has the name and the mode (`--mode`, `light` by default), and `theme.css`, which lists every token of the design system with the line that says what it is for: the semantic ones set to the values of the shipped theme of that mode (or of `--from`), and the basic ones as comments with their defaults. It SHALL refuse a name that is not letters, digits, `-` and `_`, a folder that already exists, and a `--from` that is not a shipped theme, and it SHALL write nothing then.

#### Scenario: A new theme {#S1}
- **WHEN** `web theme init ocean --mode dark` runs in a project with `web: themes: design/themes`
- **THEN** `design/themes/ocean/theme.json` names `ocean` and the mode `dark`, `theme.css` has `:root[data-theme="ocean"]` with every semantic token set to the value of the dark theme and every basic token as a comment, and the theme is one the server lists

#### Scenario: What it refuses {#S2}
- **WHEN** it is given a name with a slash, a name whose folder exists, and a `--from` that no theme has
- **THEN** each fails with a message that says what to change, and nothing is written
