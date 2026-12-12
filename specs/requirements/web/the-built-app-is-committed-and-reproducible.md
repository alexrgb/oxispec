---
id: REQ-WEB-0004
type: requirement
status: accepted
date: 2026-12-12
---
### Requirement: The built app is committed and reproducible
The system SHALL keep the built files of the web app in the repository, in the folder the binary will carry, build them from the sources and the lock file with no change from one build to the next, and fail CI when the committed files differ from a build of the sources.

#### Scenario: Two builds {#S1}
- **WHEN** the app is built twice from the same sources
- **THEN** the two folders have the same files with the same bytes
