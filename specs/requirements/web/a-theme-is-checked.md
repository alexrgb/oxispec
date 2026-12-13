---
id: REQ-WEB-0023
type: requirement
status: accepted
date: 2026-12-13
---
### Requirement: A theme is checked
The system SHALL, for `oxispec web theme check [NAME]`, read the theme of that name, or every theme of the project, and report as errors a `theme.json` that is not valid, a `theme.css` that does not use the selector of its name, a token it sets or uses that the design system does not have, and a pair of colours whose contrast is below what can be read (4.5 to 1 for text and for links, 3 to 1 for the ring of the focus); and as a warning each semantic token it leaves out, which then has the default of the design system, and each colour it uses that cannot be read to compute a contrast. It SHALL exit with 1 when there is an error, and 0 when there are only warnings, and with `--json` it SHALL print the same findings as JSON.

#### Scenario: A good theme {#S1}
- **WHEN** a theme made by `web theme init` is checked
- **THEN** it has no error and no warning, and the exit code is 0

#### Scenario: A theme with faults {#S2}
- **WHEN** a theme sets `--surfce`, whose `theme.json` has a mode that is neither `light` nor `dark`, or whose `theme.css` has the selector of another name
- **THEN** each is an error that names the token, the file or the selector, and the exit code is 1

#### Scenario: Colours that cannot be read {#S3}
- **WHEN** a theme gives the text and the surface nearly the same colour, and another leaves out `--accent` and sets `--text` to a colour that is not a hex value
- **THEN** the first has an error that names the pair and the ratio, and the second has a warning for the token left out and one for the colour that cannot be read, and its exit code is 0
