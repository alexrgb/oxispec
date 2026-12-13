---
id: REQ-SERVE-0007
type: requirement
status: accepted
date: 2026-12-13
---
### Requirement: The structure has the areas with their coverage
The system SHALL add to the answer of `/api/v1/structure` the areas of the project, each the folder that holds some requirements, with the number of its requirements and how many are implemented, the number of its scenarios and how many a test verifies, and the files of code that implement and the files of tests that verify its requirements, and SHALL leave `areas` out of the answer when the project has no `tests` module, as nothing would be known about its code.

#### Scenario: The areas {#S1}
- **WHEN** a client with a full token asks for the structure of a project with two areas, one with all of its requirements implemented and verified and one with a requirement that nothing implements and a scenario that no test verifies
- **THEN** each area has its folder and name, its counts, and the paths of its code and its tests, and the second area counts one requirement less implemented and one scenario less verified than it has

#### Scenario: No tests module {#S2}
- **WHEN** the project has no `tests` module
- **THEN** the structure has the counts of `spec_status` and no `areas`
