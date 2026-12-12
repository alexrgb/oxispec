---
id: REQ-WEB-0001
type: requirement
status: accepted
date: 2026-12-12
---
### Requirement: The look of the app is made of tokens
The system SHALL keep every colour, type, space, radius, border, shadow and motion value of the web app as a named token in one file, in a layer of basic values and a layer of names for what they are used for, and SHALL fail the check of styles on a colour, a length, a font or a shadow written in the style of a component instead of a token.

#### Scenario: A value in a component {#S1}
- **WHEN** the style of a component has a colour (`#fff`, `rgb(...)`, a colour name), a length in `px` or `rem`, a font family or a shadow that is not a token
- **THEN** the check fails and names the file, the line and the value, and a style that uses only `var(--...)`, `0`, `none`, `inherit`, unitless numbers and percentages passes

#### Scenario: The files that hold values {#S2}
- **WHEN** the check runs on the file of tokens and on the files of themes
- **THEN** they may hold values, and the file of tokens names a purpose for every token
