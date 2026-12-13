---
id: REQ-WEB-0020
type: requirement
status: accepted
date: 2026-12-13
---
### Requirement: The print view can be told the theme
The system SHALL let the address of the print view name a theme with `theme=NAME`, and draw the view in exactly that theme when there is one of that name, shipped or of the project, whatever its mode and whatever the reader chose, so that a program that prints the page for a project can ask for the look the project chose. Without `theme` the view keeps the rule of a light page.

#### Scenario: A named theme {#S1}
- **WHEN** the address is `#/print?theme=dark`, and then `#/print?theme=unknown`, and then `#/print` while the reader reads in the dark theme
- **THEN** the first is parsed with that theme and drawn in the dark theme, the second is drawn as a print without a theme is, and the third is drawn in a light theme
