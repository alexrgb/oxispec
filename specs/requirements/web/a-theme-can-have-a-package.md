---
id: REQ-WEB-0025
type: requirement
status: accepted
date: 2026-12-13
---
### Requirement: A theme can have a package
The system SHALL, for `oxispec web theme init NAME --package`, write in the folder of the theme, besides `theme.json` and `theme.css`, a `package.json` that depends on `@oxispec/design` of the version of this oxispec and has a script `preview` that runs `oxispec-design preview .`, and a `.gitignore` for `node_modules`. Without `--package` it SHALL write only `theme.json` and `theme.css`.

#### Scenario: A theme with a package {#S1}
- **WHEN** `web theme init ocean --package` is run
- **THEN** the folder has a `package.json` with the dependency on `@oxispec/design` at the version of oxispec and the script `preview`, and `web theme check ocean` still exits with 0

#### Scenario: A theme without {#S2}
- **WHEN** `web theme init ocean` is run
- **THEN** the folder has no `package.json`
