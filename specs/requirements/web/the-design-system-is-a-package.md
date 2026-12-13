---
id: REQ-WEB-0024
type: requirement
status: accepted
date: 2026-12-13
---
### Requirement: The design system is a package
The system SHALL build, from the sources of the web app, a package named `@oxispec/design` with the same version as oxispec, that can be published as a public package. It SHALL hold the file of the tokens and the two shipped themes, the base styles, the list of tokens as JSON (`tokens.json`), the React components with their styles and stories, and the command `oxispec-design preview`, which opens the stories in a theme that is given. It SHALL hold no test and no file that the components do not need, and every file that a component imports SHALL be in the package or be one of the dependencies the package names.

#### Scenario: The files and the manifest {#S1}
- **WHEN** the package is built
- **THEN** `package.json` has the name `@oxispec/design`, the version of oxispec, public access, and the bin `oxispec-design`; `tokens.json` is the one of the build of the app; every component is exported from the index; and there is no test file

#### Scenario: Every import is there {#S2}
- **WHEN** the files of the package are read
- **THEN** each relative import names a file in the package, and each other import names a dependency or a peer dependency of the package
